//! Streaming parallel corpus walker with per-source-group heartbeat output.
//!
//! Shared by every `vanilla-inspector` subcommand that needs to walk
//! every resource of a given type across the install (roundtrip
//! validators, field-frequency surveys, bulk exports).
//!
//! ## Shape
//!
//! ```ignore
//! Corpus::new(&vfs).for_each(
//!     ResourceType::Utc,
//!     MyStats::default,
//!     |resref, data| parse_one(resref, data),  // parallel, many threads
//!     |acc, item| acc.absorb(item),             // serial, single thread
//! )?;
//! ```
//!
//! `worker` runs in parallel across many threads pulling from a
//! bounded queue. `combine` runs serially on the calling thread,
//! folding each per-resource `Item` into the accumulator as workers
//! produce results. The accumulator never needs to be `Sync`.
//!
//! ## Streaming pipeline
//!
//! Three roles, each on its own OS thread (spawned via
//! `std::thread::scope` so they can borrow from the calling stack):
//!
//! 1. **Producer.** Runs `GameVfs::for_each_resource(_pair)`, tracks
//!    tier transitions to emit the stderr heartbeat, and sends owned
//!    byte tuples through a bounded `crossbeam-channel`.
//! 2. **Workers.** N threads pulling work items from the channel,
//!    running `worker`, pushing results through a second bounded
//!    channel.
//! 3. **Reducer.** The calling thread reads results and folds them
//!    into the accumulator via `combine`.
//!
//! ## Memory bound
//!
//! Total in-flight items at any moment is roughly
//! `2 * channel_cap + worker_count` (one batch in the work queue,
//! one currently being processed per worker, one batch in the result
//! queue). With `channel_cap = max(worker_count, 4)`, that caps at
//! `~3 * worker_count` items regardless of how large any individual
//! tier group is. Compared to the prior buffer-per-tier-group
//! design, this keeps memory bounded even when chitin yields
//! thousands of resources in a single group.
//!
//! ## Why not push this into rakata-extract
//!
//! See `feedback_parallelism_strategy` memory note. The library
//! stays sync and tool-layer code picks the parallelism strategy.

use std::thread;

use crossbeam_channel::{bounded, Sender};

use rakata_core::{ResRef, ResourceType};
use rakata_extract::{GameVfs, GameVfsError, ResourceOrigin};

/// Builds streaming parallel walks of every resource of a given type
/// across the install, with per-source-group heartbeat output.
pub struct Corpus<'a> {
    vfs: &'a GameVfs,
    worker_count: usize,
}

impl<'a> Corpus<'a> {
    /// Wraps a [`GameVfs`] for corpus iteration. Worker count defaults
    /// to the platform's reported parallelism (cores / hardware
    /// threads), falling back to 4 if the query fails.
    pub fn new(vfs: &'a GameVfs) -> Self {
        let worker_count = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        Self { vfs, worker_count }
    }

    /// Walks every resource of `resource_type` through the streaming
    /// pipeline. `worker` runs in parallel; `combine` folds each
    /// per-resource `Item` into the accumulator serially as results
    /// arrive.
    ///
    /// Bubbles up [`GameVfsError`] from the underlying tier walk;
    /// the per-resource `worker` is infallible by contract
    /// (consumers encode failure in `Item`).
    pub fn for_each<I, A>(
        &self,
        resource_type: ResourceType,
        identity: impl FnOnce() -> A,
        worker: impl Fn(&ResRef, &[u8]) -> I + Send + Sync,
        combine: impl FnMut(A, I) -> A,
    ) -> Result<A, GameVfsError>
    where
        I: Send,
        A: Send,
    {
        let module_total = self.vfs.list_modules().map(|m| m.len()).unwrap_or(0);
        let vfs = self.vfs;
        run_pipeline(
            self.worker_count,
            identity,
            move |(r, d): (ResRef, Vec<u8>)| worker(&r, &d),
            combine,
            move |work_tx: Sender<(ResRef, Vec<u8>)>| {
                let mut current_group: Option<String> = None;
                let mut module_index: usize = 0;
                vfs.for_each_resource(resource_type, |resref, data, origin| {
                    announce_group(&origin, &mut current_group, &mut module_index, module_total);
                    // SendError here would mean every worker has
                    // exited (panic / dropped scope). The walk can't
                    // be aborted from the callback either way, so we
                    // swallow and let the walk run to completion.
                    let _ = work_tx.send((*resref, data.to_vec()));
                })
            },
        )
    }

    /// Paired variant of [`Self::for_each`]: primary + optional
    /// companion (e.g. MDL+MDX). Tier coverage and companion
    /// resolution rules are inherited from
    /// [`GameVfs::for_each_resource_pair`].
    pub fn for_each_pair<I, A>(
        &self,
        primary: ResourceType,
        companion: ResourceType,
        identity: impl FnOnce() -> A,
        worker: impl Fn(&ResRef, &[u8], Option<&[u8]>) -> I + Send + Sync,
        combine: impl FnMut(A, I) -> A,
    ) -> Result<A, GameVfsError>
    where
        I: Send,
        A: Send,
    {
        let module_total = self.vfs.list_modules().map(|m| m.len()).unwrap_or(0);
        let vfs = self.vfs;
        run_pipeline(
            self.worker_count,
            identity,
            move |(r, p, c): (ResRef, Vec<u8>, Option<Vec<u8>>)| worker(&r, &p, c.as_deref()),
            combine,
            move |work_tx: Sender<(ResRef, Vec<u8>, Option<Vec<u8>>)>| {
                let mut current_group: Option<String> = None;
                let mut module_index: usize = 0;
                vfs.for_each_resource_pair(
                    primary,
                    companion,
                    |resref, primary, companion, origin| {
                        announce_group(
                            &origin,
                            &mut current_group,
                            &mut module_index,
                            module_total,
                        );
                        let _ = work_tx.send((
                            *resref,
                            primary.to_vec(),
                            companion.map(|c| c.to_vec()),
                        ));
                    },
                )
            },
        )
    }
}

/// Generic streaming pipeline. Shared between `for_each` and
/// `for_each_pair`; the only thing that varies is the work-item type
/// and how the producer yields it.
fn run_pipeline<Item, I, A>(
    worker_count: usize,
    identity: impl FnOnce() -> A,
    worker: impl Fn(Item) -> I + Send + Sync,
    mut combine: impl FnMut(A, I) -> A,
    producer: impl FnOnce(Sender<Item>) -> Result<(), GameVfsError> + Send,
) -> Result<A, GameVfsError>
where
    Item: Send,
    I: Send,
    A: Send,
{
    // Bound channels at `max(worker_count, 4)` so producer can keep
    // every worker fed without ballooning memory when one worker
    // stalls. See the module-level "Memory bound" doc for the full
    // accounting.
    let channel_cap = worker_count.max(4);
    let (work_tx, work_rx) = bounded::<Item>(channel_cap);
    let (result_tx, result_rx) = bounded::<I>(channel_cap);
    let worker = &worker;

    thread::scope(|s| -> Result<A, GameVfsError> {
        for _ in 0..worker_count {
            let rx = work_rx.clone();
            let tx = result_tx.clone();
            s.spawn(move || {
                while let Ok(item) = rx.recv() {
                    let out = worker(item);
                    if tx.send(out).is_err() {
                        break;
                    }
                }
            });
        }
        // Drop the originals so the only living clones are the
        // workers'. When producer finishes and drops `work_tx`,
        // workers see EOF on `work_rx`. When workers exit and drop
        // their `result_tx` clones, the reducer sees EOF on
        // `result_rx`.
        drop(work_rx);
        drop(result_tx);

        let producer_handle = s.spawn(move || producer(work_tx));

        let mut acc = identity();
        while let Ok(item) = result_rx.recv() {
            acc = combine(acc, item);
        }

        producer_handle.join().expect("producer thread panicked")?;
        Ok(acc)
    })
}

/// Detect a tier-group transition and emit the heartbeat. Mutates
/// `current_group` and `module_index` in place.
fn announce_group(
    origin: &ResourceOrigin,
    current_group: &mut Option<String>,
    module_index: &mut usize,
    module_total: usize,
) {
    let label = group_label(origin);
    if current_group.as_deref() == Some(label.as_str()) {
        return;
    }
    if matches!(origin, ResourceOrigin::Module { .. }) {
        *module_index += 1;
        eprintln!("[{module_index}/{module_total}] module {label}");
    } else {
        eprintln!("[{label}]");
    }
    *current_group = Some(label);
}

fn group_label(origin: &ResourceOrigin) -> String {
    match origin {
        ResourceOrigin::Module { name, .. } => name.clone(),
        ResourceOrigin::Chitin { .. } => "<chitin>".to_string(),
        ResourceOrigin::OverrideDir { .. } => "<override>".to_string(),
        ResourceOrigin::ExtraOverride { .. } => "<extra-override>".to_string(),
    }
}
