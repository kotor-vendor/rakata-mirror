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
//! 1. **Producer.** Runs a `GameVfs` enumeration, tracks tier transitions
//!    to emit the stderr heartbeat, and sends owned byte tuples through a
//!    bounded `crossbeam-channel`.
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
use rakata_extract::{GameVfs, GameVfsError, ResolutionDefect, ResourceOrigin};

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

    /// Override the worker thread count. Values below 1 clamp to 1.
    /// Used when the caller wants deterministic single-threaded
    /// output (`--threads 1`) or to override an underreported
    /// `available_parallelism()` on bespoke hardware.
    pub fn with_thread_count(mut self, count: usize) -> Self {
        self.worker_count = count.max(1);
        self
    }

    /// Walks every resource of `resource_type` through the streaming
    /// pipeline. `worker` runs in parallel; `combine` folds each
    /// per-resource `Item` into the accumulator serially as results
    /// arrive.
    ///
    /// Bubbles up [`GameVfsError`] from the underlying tier walk;
    /// the per-resource `worker` is infallible by contract
    /// (consumers encode failure in `Item`).
    /// # Every copy, not every resolved resource
    ///
    /// Walks `GameVfs::for_each_resource_copy`, so a resref present in many
    /// containers is visited once per container. That is what a survey wants
    /// and the opposite of what resolution wants: every module ships a
    /// `module.ifo`, and counting them through the resolution contract
    /// reports one.
    ///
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
                vfs.for_each_resource_copy(resource_type, |resref, data, origin| {
                    announce_group(&origin, &mut current_group, &mut module_index, module_total);
                    // SendError here would mean every worker has
                    // exited (panic / dropped scope). The walk can't
                    // be aborted from the callback either way, so we
                    // swallow and let the walk run to completion.
                    let _ = work_tx.send((*resref, data.to_vec()));
                })
                .map(report_defects)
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
                .map(report_defects)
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
/// Announces entries a tier held and could not read, then discards the list.
///
/// A corpus sweep reaching a damaged archive entry is a finding about the
/// install, not an error for the sweep: the walk skipped it and carried on. It
/// still has to be said out loud, because the alternative is a survey that
/// silently covered less than it reports.
fn report_defects(defects: Vec<ResolutionDefect>) {
    if defects.is_empty() {
        return;
    }
    eprintln!("[warning] {} unreadable entries skipped:", defects.len());
    for defect in &defects {
        let name = defect
            .resref
            .map_or_else(|| "<unnamed entry>".to_string(), |r| r.to_string());
        eprintln!("  {name} in {:?}: {}", defect.tier, defect.reason);
    }
}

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
        ResourceOrigin::TexturePack { archive, .. } => format!("<{archive}>"),
        ResourceOrigin::OverrideDir { .. } => "<override>".to_string(),
        ResourceOrigin::ExtraOverride { .. } => "<extra-override>".to_string(),
        // Corpus passes run against an install with no save mounted, so this
        // is unreachable today. Labelled rather than lumped in with the
        // install tiers so a save-aware pass reads correctly if one arrives.
        ResourceOrigin::Save { module: Some(name) } => format!("<save:{name}>"),
        ResourceOrigin::Save { module: None } => "<save>".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_core::ResourceTypeCode;
    use rakata_extract::game_vfs::OverrideInput;
    use rakata_extract::OverrideSource;

    /// Build an `OverrideSource` from `(resref, type, bytes)` tuples
    /// with a synthetic source label per entry. The label is only
    /// used by the override source's collision-tie-break logic; the
    /// corpus tests don't exercise that path.
    fn make_override(entries: &[(&str, ResourceType, Vec<u8>)]) -> OverrideSource {
        let inputs = entries
            .iter()
            .map(|(resref, ty, data)| OverrideInput {
                resref: (*resref).to_string(),
                resource_type: ResourceTypeCode::from(*ty),
                payload: rakata_extract::OverridePayload::Bytes(data.clone()),
                source_label: format!("test/{resref}"),
            })
            .collect();
        OverrideSource::from_inputs(inputs).expect("valid override inputs")
    }

    #[test]
    fn for_each_empty_vfs_calls_combine_zero_times() {
        let vfs = GameVfs::new();
        // identity returns a sentinel; if combine is ever called,
        // the value mutates and the assertion fails.
        let acc = Corpus::new(&vfs)
            .for_each(
                ResourceType::Uti,
                || 42u32,
                |_, _| 1u32,
                |_acc, _item| panic!("combine should not be called on empty vfs"),
            )
            .expect("walk failed");
        assert_eq!(acc, 42);
    }

    #[test]
    fn for_each_processes_every_override_item_exactly_once() {
        // Sum-based check is order-independent so the test doesn't
        // depend on worker scheduling.
        let entries: Vec<(String, ResourceType, Vec<u8>)> = (0..500)
            .map(|i| (format!("u{i:04}"), ResourceType::Uti, vec![]))
            .collect();
        let entries_ref: Vec<(&str, ResourceType, Vec<u8>)> = entries
            .iter()
            .map(|(r, t, d)| (r.as_str(), *t, d.clone()))
            .collect();
        let vfs = GameVfs::new().with_override(make_override(&entries_ref));

        let count = Corpus::new(&vfs)
            .for_each(
                ResourceType::Uti,
                || 0u32,
                |_, _| 1u32,
                |acc, item| acc + item,
            )
            .expect("walk failed");
        assert_eq!(count, 500);
    }

    #[test]
    fn for_each_worker_receives_resource_bytes() {
        let entries = [
            ("alpha", ResourceType::Uti, vec![1, 2, 3]),
            ("beta", ResourceType::Uti, vec![4, 5, 6, 7]),
            ("gamma", ResourceType::Uti, vec![8]),
        ];
        let vfs = GameVfs::new().with_override(make_override(&entries));

        let total_bytes = Corpus::new(&vfs)
            .for_each(
                ResourceType::Uti,
                || 0usize,
                |_, data| data.len(),
                |acc, len| acc + len,
            )
            .expect("walk failed");
        assert_eq!(total_bytes, 3 + 4 + 1);
    }

    #[test]
    fn for_each_skips_resources_of_other_types() {
        let entries = [
            ("a", ResourceType::Uti, vec![]),
            ("b", ResourceType::Utc, vec![]),
            ("c", ResourceType::Uti, vec![]),
            ("d", ResourceType::Utd, vec![]),
        ];
        let vfs = GameVfs::new().with_override(make_override(&entries));

        let uti_count = Corpus::new(&vfs)
            .for_each(
                ResourceType::Uti,
                || 0u32,
                |_, _| 1u32,
                |acc, item| acc + item,
            )
            .expect("walk failed");
        assert_eq!(uti_count, 2);
    }

    #[test]
    fn for_each_pair_companion_missing_yields_none() {
        // Single MDL with no MDX companion.
        let entries = [("model", ResourceType::Mdl, vec![1, 2, 3])];
        let vfs = GameVfs::new().with_override(make_override(&entries));

        let companion_present = Corpus::new(&vfs)
            .for_each_pair(
                ResourceType::Mdl,
                ResourceType::Mdx,
                || false,
                |_, _, c| c.is_some(),
                |_, has_companion| has_companion,
            )
            .expect("walk failed");
        assert!(!companion_present);
    }

    #[test]
    fn for_each_pair_companion_present_yields_some_with_bytes() {
        let entries = [
            ("model", ResourceType::Mdl, vec![1, 2, 3]),
            ("model", ResourceType::Mdx, vec![10, 20, 30, 40]),
        ];
        let vfs = GameVfs::new().with_override(make_override(&entries));

        // Worker returns the companion length (0 if missing); single
        // primary means combine sees one item.
        let companion_len = Corpus::new(&vfs)
            .for_each_pair(
                ResourceType::Mdl,
                ResourceType::Mdx,
                || 0usize,
                |_, _, c| c.map(<[u8]>::len).unwrap_or(0),
                |_, len| len,
            )
            .expect("walk failed");
        assert_eq!(companion_len, 4);
    }

    #[test]
    fn for_each_pair_yields_only_primary_type_resources() {
        // Primary MDL, plus an unrelated UTI that should not appear
        // in the pair walk at all.
        let entries = [
            ("model", ResourceType::Mdl, vec![1, 2, 3]),
            ("model", ResourceType::Mdx, vec![10, 20, 30, 40]),
            ("item", ResourceType::Uti, vec![99]),
        ];
        let vfs = GameVfs::new().with_override(make_override(&entries));

        let primary_count = Corpus::new(&vfs)
            .for_each_pair(
                ResourceType::Mdl,
                ResourceType::Mdx,
                || 0u32,
                |_, _, _| 1u32,
                |acc, item| acc + item,
            )
            .expect("walk failed");
        assert_eq!(primary_count, 1);
    }
}
