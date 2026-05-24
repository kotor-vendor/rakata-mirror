//! Parallel corpus walker with per-source-group heartbeat output.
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
//!     || MyStats::default(),
//!     |resref, data| parse_one(resref, data),  // parallel
//!     |acc, item| acc.absorb(item),             // serial
//! )?;
//! ```
//!
//! `worker` runs in parallel across resources within each source
//! group (one module, all of chitin, the `Override/` directory, one
//! extra-override layer). `combine` runs serially after each group
//! drains, so the accumulator never needs to be `Sync`. The walker
//! prints a single stderr heartbeat per group transition so users
//! can tell the corpus walk is making progress rather than wedged.
//!
//! ## Why per-group and not corpus-wide
//!
//! Buffering every resource at once would balloon memory for the
//! MDL corpus (hundreds of MB across thousands of paired MDL+MDX).
//! Per-group bounds the peak at one module's worth of bytes, which
//! comfortably fits even for chitin (the largest single group). It
//! also keeps the heartbeat meaningful: each group transition is a
//! genuine milestone.
//!
//! ## Why not push this into rakata-extract
//!
//! See `feedback_parallelism_strategy` memory note. The library
//! stays sync and tool-layer code picks the parallelism strategy.

use rakata_core::{ResRef, ResourceType};
use rakata_extract::{GameVfs, GameVfsError, ResourceOrigin};
use rayon::prelude::*;

/// Builds parallel walks of every resource of a given type across the
/// install, with per-source-group heartbeat output.
pub struct Corpus<'a> {
    vfs: &'a GameVfs,
}

impl<'a> Corpus<'a> {
    /// Wraps a [`GameVfs`] for corpus iteration.
    pub fn new(vfs: &'a GameVfs) -> Self {
        Self { vfs }
    }

    /// Walks every resource of `resource_type`. `worker` runs in
    /// parallel across resources within each source group; `combine`
    /// folds each per-resource `Item` into the accumulator serially
    /// after the group drains.
    ///
    /// Returns the final accumulator. Bubbles up [`GameVfsError`]
    /// from the underlying tier walk; the per-resource `worker` is
    /// infallible by contract (consumers encode failure in `Item`).
    // First user lands in the follow-up survey-command migration.
    #[allow(dead_code)]
    pub fn for_each<I, A>(
        &self,
        resource_type: ResourceType,
        identity: impl Fn() -> A,
        worker: impl Fn(&ResRef, &[u8]) -> I + Send + Sync,
        mut combine: impl FnMut(A, I) -> A,
    ) -> Result<A, GameVfsError>
    where
        I: Send,
        A: Send,
    {
        let module_total = self.vfs.list_modules().map(|m| m.len()).unwrap_or(0);
        let mut buffer: SingleBuffer = Vec::new();
        let mut current_group: Option<String> = None;
        let mut module_index: usize = 0;
        let mut acc: A = identity();

        self.vfs
            .for_each_resource(resource_type, |resref, data, origin| {
                let group_label = group_label(&origin);
                if current_group.as_deref() != Some(group_label.as_str()) {
                    acc = drain_single(
                        &mut buffer,
                        std::mem::replace(&mut acc, identity()),
                        &worker,
                        &mut combine,
                    );
                    emit_heartbeat(&origin, &group_label, &mut module_index, module_total);
                    current_group = Some(group_label);
                }
                buffer.push((*resref, data.to_vec()));
            })?;

        acc = drain_single(&mut buffer, acc, &worker, &mut combine);
        Ok(acc)
    }

    /// Paired variant of [`Self::for_each`]: primary + optional
    /// companion (e.g. MDL+MDX). Tier coverage and companion
    /// resolution rules are inherited from
    /// [`GameVfs::for_each_resource_pair`].
    pub fn for_each_pair<I, A>(
        &self,
        primary: ResourceType,
        companion: ResourceType,
        identity: impl Fn() -> A,
        worker: impl Fn(&ResRef, &[u8], Option<&[u8]>) -> I + Send + Sync,
        mut combine: impl FnMut(A, I) -> A,
    ) -> Result<A, GameVfsError>
    where
        I: Send,
        A: Send,
    {
        let module_total = self.vfs.list_modules().map(|m| m.len()).unwrap_or(0);
        let mut buffer: PairBuffer = Vec::new();
        let mut current_group: Option<String> = None;
        let mut module_index: usize = 0;
        let mut acc: A = identity();

        self.vfs.for_each_resource_pair(
            primary,
            companion,
            |resref, primary, companion, origin| {
                let group_label = group_label(&origin);
                if current_group.as_deref() != Some(group_label.as_str()) {
                    acc = drain_pair(
                        &mut buffer,
                        std::mem::replace(&mut acc, identity()),
                        &worker,
                        &mut combine,
                    );
                    emit_heartbeat(&origin, &group_label, &mut module_index, module_total);
                    current_group = Some(group_label);
                }
                buffer.push((*resref, primary.to_vec(), companion.map(|c| c.to_vec())));
            },
        )?;

        acc = drain_pair(&mut buffer, acc, &worker, &mut combine);
        Ok(acc)
    }
}

fn group_label(origin: &ResourceOrigin) -> String {
    match origin {
        ResourceOrigin::Module { name, .. } => name.clone(),
        ResourceOrigin::Chitin { .. } => "<chitin>".to_string(),
        ResourceOrigin::OverrideDir { .. } => "<override>".to_string(),
        ResourceOrigin::ExtraOverride { .. } => "<extra-override>".to_string(),
    }
}

fn emit_heartbeat(
    origin: &ResourceOrigin,
    group_label: &str,
    module_index: &mut usize,
    module_total: usize,
) {
    if matches!(origin, ResourceOrigin::Module { .. }) {
        *module_index += 1;
        eprintln!("[{module_index}/{module_total}] module {group_label}");
    } else {
        eprintln!("[{group_label}]");
    }
}

/// Trait alias for the single-resource worker. `Sync` so rayon can
/// share a `&Worker` across threads; `Send` for completeness.
trait SingleWorker<I>: Fn(&ResRef, &[u8]) -> I + Send + Sync {}
impl<I, F: Fn(&ResRef, &[u8]) -> I + Send + Sync> SingleWorker<I> for F {}

/// Trait alias for the paired-resource worker.
trait PairWorker<I>: Fn(&ResRef, &[u8], Option<&[u8]>) -> I + Send + Sync {}
impl<I, F: Fn(&ResRef, &[u8], Option<&[u8]>) -> I + Send + Sync> PairWorker<I> for F {}

type SingleBuffer = Vec<(ResRef, Vec<u8>)>;
type PairBuffer = Vec<(ResRef, Vec<u8>, Option<Vec<u8>>)>;

#[allow(dead_code)] // Used by `for_each`, which has its own dead-code allow until the survey-command migration lands.
fn drain_single<I, A>(
    buffer: &mut SingleBuffer,
    mut acc: A,
    worker: &impl SingleWorker<I>,
    combine: &mut impl FnMut(A, I) -> A,
) -> A
where
    I: Send,
    A: Send,
{
    if buffer.is_empty() {
        return acc;
    }
    let items: Vec<I> = buffer.par_drain(..).map(|(r, d)| worker(&r, &d)).collect();
    for item in items {
        acc = combine(acc, item);
    }
    acc
}

fn drain_pair<I, A>(
    buffer: &mut PairBuffer,
    mut acc: A,
    worker: &impl PairWorker<I>,
    combine: &mut impl FnMut(A, I) -> A,
) -> A
where
    I: Send,
    A: Send,
{
    if buffer.is_empty() {
        return acc;
    }
    let items: Vec<I> = buffer
        .par_drain(..)
        .map(|(r, p, c)| worker(&r, &p, c.as_deref()))
        .collect();
    for item in items {
        acc = combine(acc, item);
    }
    acc
}
