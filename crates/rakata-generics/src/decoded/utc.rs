//! Decoded view over [`Utc`].
//!
//! Mirrors the two-stage shape established by [`UtiProjection`] /
//! [`UtiSnapshot`] in [`super::uti`]. The projection wraps the source
//! [`Utc`] reference for file-native access; the snapshot adds the
//! resolved data the view's query methods read from. This file
//! establishes the types and entry points only; per-field scalar
//! resolution and typed list variants for classes, feats, and special
//! abilities land in subsequent commits.

use rakata_extract::TwoDaCache;

use crate::utc::Utc;

/// File-native projection of a [`Utc`].
///
/// Wraps a reference to the source UTC. Unlike
/// [`UtiProjection`](super::uti::UtiProjection), UTC has no single
/// dispatch table that must resolve at projection time; the typed
/// list dispatch (feats, classes, spells) happens at snapshot time
/// against their respective 2DAs. The projection still exists as the
/// stable handle that one or more [`UtcSnapshot`]s build from, which
/// matters for cross-scope analysis (mod conflict, vanilla vs modded,
/// save / module VFS scoping).
#[derive(Debug, Clone)]
pub struct UtcProjection<'a> {
    utc: &'a Utc,
}

/// Snapshot view over a [`Utc`], resolved against a per-scope context.
///
/// Built by [`UtcProjection::snapshot`] (or [`Utc::snapshot`] as a
/// single-scope shortcut). Carries only the source [`Utc`] reference
/// at this stage; subsequent commits add cached resolutions for race,
/// appearance, portrait, soundset, and alignment, then typed list
/// variants for classes, feats, and special abilities.
///
/// All query methods (once they exist) take `&self` and read from the
/// cached snapshot. The snapshot does not retain the [`TwoDaCache`]
/// borrow once constructed; to query under a different scope, build a
/// fresh snapshot from the same projection.
#[derive(Debug)]
pub struct UtcSnapshot<'a> {
    utc: &'a Utc,
}

impl<'a> UtcProjection<'a> {
    /// Returns a reference to the source UTC.
    pub fn as_utc(&self) -> &'a Utc {
        self.utc
    }

    /// Resolves this projection against the given context, building a
    /// [`UtcSnapshot`].
    ///
    /// Multiple snapshots can be built from one projection, each
    /// capturing its own per-scope resolved data. The projection
    /// itself is unchanged and remains reusable across calls.
    pub fn snapshot(&self, cache: &mut TwoDaCache) -> UtcSnapshot<'a> {
        // Cache borrow is taken here to establish the two-stage API
        // contract for parity with UtiProjection. The body is a
        // straight wrap at this stage; later commits resolve scalar
        // fields and typed list variants against tables loaded
        // through the borrow.
        let _ = cache;
        UtcSnapshot { utc: self.utc }
    }
}

impl<'a> UtcSnapshot<'a> {
    /// Returns a reference to the source UTC.
    pub fn as_utc(&self) -> &'a Utc {
        self.utc
    }
}

impl Utc {
    /// Builds a [`UtcProjection`] of this UTC.
    ///
    /// Unlike [`Uti::project`](crate::uti::Uti::project), UTC's
    /// projection takes no context: typed list dispatch happens at
    /// snapshot time against per-list 2DAs (`classes.2da`, `feat.2da`,
    /// `spells.2da`) rather than against one dispatch table at
    /// projection time. The projection stays cheap and scope-free,
    /// ready to feed one or more snapshots.
    pub fn project(&self) -> UtcProjection<'_> {
        UtcProjection { utc: self }
    }

    /// Builds a [`UtcSnapshot`] of this UTC against the given 2DA
    /// cache. Single-scope shortcut equivalent to
    /// `self.project().snapshot(cache)`.
    ///
    /// For multi-scope workflows (mod conflict analysis, vanilla vs
    /// modded diffs), call [`Utc::project`] once and
    /// [`UtcProjection::snapshot`] per scope.
    pub fn snapshot(&self, cache: &mut TwoDaCache) -> UtcSnapshot<'_> {
        self.project().snapshot(cache)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_extract::Resolver;

    #[test]
    fn project_returns_projection_wrapping_source() {
        let utc = Utc::default();
        let projection = utc.project();
        // Reference identity confirms the projection borrows the
        // source rather than cloning it.
        assert!(std::ptr::eq(projection.as_utc(), &utc));
    }

    #[test]
    fn snapshot_returns_snapshot_wrapping_source() {
        let utc = Utc::default();
        let resolver = Resolver::new();
        let mut cache = TwoDaCache::new(&resolver);

        let snapshot = utc.snapshot(&mut cache);
        assert!(std::ptr::eq(snapshot.as_utc(), &utc));
    }

    #[test]
    fn sugar_snapshot_matches_project_then_snapshot() {
        let utc = Utc::default();
        let resolver = Resolver::new();

        let mut sugar_cache = TwoDaCache::new(&resolver);
        let sugar = utc.snapshot(&mut sugar_cache);

        let mut explicit_cache = TwoDaCache::new(&resolver);
        let explicit = utc.project().snapshot(&mut explicit_cache);

        // Both paths point at the same source UTC.
        assert!(std::ptr::eq(sugar.as_utc(), explicit.as_utc()));
    }

    #[test]
    fn one_projection_feeds_independent_snapshots() {
        let utc = Utc::default();
        let resolver = Resolver::new();
        let projection = utc.project();

        let mut cache_a = TwoDaCache::new(&resolver);
        let mut cache_b = TwoDaCache::new(&resolver);

        let snap_a = projection.snapshot(&mut cache_a);
        let snap_b = projection.snapshot(&mut cache_b);

        // The projection stays reusable; each snapshot independently
        // wraps the same source UTC ready for per-scope resolution.
        assert!(std::ptr::eq(snap_a.as_utc(), &utc));
        assert!(std::ptr::eq(snap_b.as_utc(), &utc));
    }
}
