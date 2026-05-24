//! Decoded view over [`Utc`].
//!
//! Mirrors the two-stage shape established by [`UtiProjection`] /
//! [`UtiSnapshot`] in [`super::uti`]. The projection wraps the source
//! [`Utc`] reference for file-native access; the snapshot adds the
//! resolved data the view's query methods read from. Subsequent
//! commits add typed list variants for classes, feats, and special
//! abilities; this stage covers the scalar-id resolutions.

use rakata_extract::{tables, TwoDaCache};
use rakata_formats::twoda::TwoDa;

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
/// single-scope shortcut). Carries the source [`Utc`] plus cached
/// scalar-id resolutions for race, appearance, portrait, and
/// soundset. Subsequent commits add typed list variants for classes,
/// feats, and special abilities.
///
/// All query methods take `&self` and read from the cached snapshot.
/// The snapshot does not retain the [`TwoDaCache`] borrow once
/// constructed; to query under a different scope, build a fresh
/// snapshot from the same projection.
#[derive(Debug)]
pub struct UtcSnapshot<'a> {
    utc: &'a Utc,
    race_info: Option<RaceInfo>,
    appearance_info: Option<AppearanceInfo>,
    portrait_info: Option<PortraitInfo>,
    soundset_info: Option<SoundsetInfo>,
}

/// Cached subset of a `racialtypes.2da` row, taken once at snapshot
/// time so [`UtcSnapshot::race_label`] can answer without holding a
/// 2DA cache borrow.
#[derive(Debug, Clone, Default)]
struct RaceInfo {
    label: Option<String>,
}

/// Cached subset of an `appearance.2da` row.
#[derive(Debug, Clone, Default)]
struct AppearanceInfo {
    label: Option<String>,
}

/// Cached subset of a `portraits.2da` row.
#[derive(Debug, Clone, Default)]
struct PortraitInfo {
    label: Option<String>,
}

/// Cached subset of a `soundset.2da` row.
#[derive(Debug, Clone, Default)]
struct SoundsetInfo {
    label: Option<String>,
}

impl RaceInfo {
    fn from_row(table: &TwoDa, race_id: u8) -> Option<Self> {
        let row = usize::from(race_id);
        if row >= table.rows.len() {
            return None;
        }
        Some(Self {
            label: table.cell(row, "label").map(str::to_string),
        })
    }
}

impl AppearanceInfo {
    fn from_row(table: &TwoDa, appearance_id: u16) -> Option<Self> {
        let row = usize::from(appearance_id);
        if row >= table.rows.len() {
            return None;
        }
        Some(Self {
            label: table.cell(row, "label").map(str::to_string),
        })
    }
}

impl PortraitInfo {
    fn from_row(table: &TwoDa, portrait_id: u16) -> Option<Self> {
        let row = usize::from(portrait_id);
        if row >= table.rows.len() {
            return None;
        }
        Some(Self {
            label: table.cell(row, "label").map(str::to_string),
        })
    }
}

impl SoundsetInfo {
    fn from_row(table: &TwoDa, soundset_id: u16) -> Option<Self> {
        let row = usize::from(soundset_id);
        if row >= table.rows.len() {
            return None;
        }
        Some(Self {
            label: table.cell(row, "label").map(str::to_string),
        })
    }
}

impl<'a> UtcProjection<'a> {
    /// Returns a reference to the source UTC.
    pub fn as_utc(&self) -> &'a Utc {
        self.utc
    }

    /// Resolves this projection against the given context, building a
    /// [`UtcSnapshot`].
    ///
    /// Loads `racialtypes.2da`, `appearance.2da`, `portraits.2da`, and
    /// `soundset.2da` (each tolerated as missing) and caches the row
    /// the UTC's corresponding id field points at. Multiple snapshots
    /// can be built from one projection, each capturing its own
    /// per-scope resolved data. The projection itself is unchanged
    /// and remains reusable across calls.
    pub fn snapshot(&self, cache: &mut TwoDaCache) -> UtcSnapshot<'a> {
        let race_info = cache
            .twoda(tables::RACIALTYPES)
            .ok()
            .and_then(|table| RaceInfo::from_row(table, self.utc.race_id));
        let appearance_info = cache
            .twoda(tables::APPEARANCE)
            .ok()
            .and_then(|table| AppearanceInfo::from_row(table, self.utc.appearance_id));
        let portrait_info = cache
            .twoda(tables::PORTRAITS)
            .ok()
            .and_then(|table| PortraitInfo::from_row(table, self.utc.portrait_id));
        let soundset_info = cache
            .twoda("soundset")
            .ok()
            .and_then(|table| SoundsetInfo::from_row(table, self.utc.soundset_id));
        UtcSnapshot {
            utc: self.utc,
            race_info,
            appearance_info,
            portrait_info,
            soundset_info,
        }
    }
}

impl<'a> UtcSnapshot<'a> {
    /// Returns a reference to the source UTC.
    pub fn as_utc(&self) -> &'a Utc {
        self.utc
    }

    /// Returns the `label` cell from `racialtypes.2da` at the UTC's
    /// `race_id` row.
    ///
    /// Returns `None` when `racialtypes.2da` is unavailable, the
    /// `race_id` does not resolve to a row, or the cell is missing.
    pub fn race_label(&self) -> Option<&str> {
        self.race_info.as_ref()?.label.as_deref()
    }

    /// Returns the `label` cell from `appearance.2da` at the UTC's
    /// `appearance_id` row.
    ///
    /// Returns `None` when `appearance.2da` is unavailable, the
    /// `appearance_id` does not resolve to a row, or the cell is
    /// missing.
    pub fn appearance_label(&self) -> Option<&str> {
        self.appearance_info.as_ref()?.label.as_deref()
    }

    /// Returns the `label` cell from `portraits.2da` at the UTC's
    /// `portrait_id` row.
    ///
    /// Returns `None` when `portraits.2da` is unavailable, the
    /// `portrait_id` does not resolve to a row, or the cell is
    /// missing.
    pub fn portrait_label(&self) -> Option<&str> {
        self.portrait_info.as_ref()?.label.as_deref()
    }

    /// Returns the `label` cell from `soundset.2da` at the UTC's
    /// `soundset_id` row.
    ///
    /// Returns `None` when `soundset.2da` is unavailable, the
    /// `soundset_id` does not resolve to a row, or the cell is
    /// missing.
    pub fn soundset_label(&self) -> Option<&str> {
        self.soundset_info.as_ref()?.label.as_deref()
    }

    /// Returns the UTC's `alignment` (good / evil axis), clamped to
    /// the engine's hard maximum of `100`.
    ///
    /// The engine's UTC loader applies the same clamp on read (see
    /// `CSWSCreatureStats::ReadStatsFromGff` in the UTC engine audit),
    /// so any UTC carrying a raw value above `100` will display as
    /// `100` at runtime regardless of what the GFF says.
    pub fn alignment(&self) -> u8 {
        self.utc.alignment.min(100)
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
    use rakata_core::{ResourceType, ResourceTypeCode};
    use rakata_extract::{OverrideSource, Resolver, ResolverSourceRef};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDaRow};

    fn label_only_2da(rows: &[(usize, &str)]) -> TwoDa {
        let max_row = rows.iter().map(|(idx, _)| *idx).max().unwrap_or(0);
        let mut table_rows = Vec::with_capacity(max_row + 1);
        for row_index in 0..=max_row {
            let label = rows
                .iter()
                .find(|(idx, _)| *idx == row_index)
                .map(|(_, label)| (*label).to_string())
                .unwrap_or_default();
            table_rows.push(TwoDaRow {
                label: row_index.to_string(),
                cells: vec![label],
            });
        }
        TwoDa {
            headers: vec!["label".to_string()],
            rows: table_rows,
        }
    }

    fn add_2da_entry(overrides: &mut OverrideSource, name: &str, table: &TwoDa) {
        let bytes = write_twoda_to_vec(table).expect("serialize 2da fixture");
        overrides
            .add_entry(
                name,
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add override entry");
    }

    #[test]
    fn project_returns_projection_wrapping_source() {
        let utc = Utc::default();
        let projection = utc.project();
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

        assert!(std::ptr::eq(snap_a.as_utc(), &utc));
        assert!(std::ptr::eq(snap_b.as_utc(), &utc));
    }

    #[test]
    fn race_label_resolves_against_racialtypes_2da() {
        let utc = Utc {
            race_id: 6,
            ..Utc::default()
        };
        let racialtypes = label_only_2da(&[(6, "Human")]);
        let mut overrides = OverrideSource::new();
        add_2da_entry(&mut overrides, "racialtypes", &racialtypes);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut cache = TwoDaCache::new(&resolver);

        let snapshot = utc.snapshot(&mut cache);
        assert_eq!(snapshot.race_label(), Some("Human"));
    }

    #[test]
    fn race_label_returns_none_when_race_id_is_out_of_range() {
        // racialtypes.2da has 2 rows, but utc.race_id = 99.
        let utc = Utc {
            race_id: 99,
            ..Utc::default()
        };
        let racialtypes = label_only_2da(&[(0, "Human"), (1, "Droid")]);
        let mut overrides = OverrideSource::new();
        add_2da_entry(&mut overrides, "racialtypes", &racialtypes);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut cache = TwoDaCache::new(&resolver);

        let snapshot = utc.snapshot(&mut cache);
        assert!(snapshot.race_label().is_none());
    }

    #[test]
    fn race_label_returns_none_when_racialtypes_unavailable() {
        let utc = Utc {
            race_id: 6,
            ..Utc::default()
        };
        // Resolver knows nothing about racialtypes.2da.
        let resolver = Resolver::new();
        let mut cache = TwoDaCache::new(&resolver);

        let snapshot = utc.snapshot(&mut cache);
        assert!(snapshot.race_label().is_none());
    }

    #[test]
    fn appearance_portrait_soundset_labels_resolve_via_their_2das() {
        let utc = Utc {
            appearance_id: 12,
            portrait_id: 34,
            soundset_id: 56,
            ..Utc::default()
        };
        let appearance = label_only_2da(&[(12, "Male_Caucasian_Tough")]);
        let portraits = label_only_2da(&[(34, "po_pmhc01")]);
        let soundset = label_only_2da(&[(56, "n_default")]);
        let mut overrides = OverrideSource::new();
        add_2da_entry(&mut overrides, "appearance", &appearance);
        add_2da_entry(&mut overrides, "portraits", &portraits);
        add_2da_entry(&mut overrides, "soundset", &soundset);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut cache = TwoDaCache::new(&resolver);

        let snapshot = utc.snapshot(&mut cache);
        assert_eq!(snapshot.appearance_label(), Some("Male_Caucasian_Tough"));
        assert_eq!(snapshot.portrait_label(), Some("po_pmhc01"));
        assert_eq!(snapshot.soundset_label(), Some("n_default"));
    }

    #[test]
    fn alignment_returns_raw_value_when_in_range() {
        let utc = Utc {
            alignment: 50,
            ..Utc::default()
        };
        let resolver = Resolver::new();
        let mut cache = TwoDaCache::new(&resolver);

        let snapshot = utc.snapshot(&mut cache);
        assert_eq!(snapshot.alignment(), 50);
    }

    #[test]
    fn alignment_clamps_at_one_hundred_to_match_engine_load_behavior() {
        // Engine's GoodEvil clamp ceiling is 100; a UTC carrying a
        // raw 200 displays as 100 at runtime regardless of what the
        // GFF says.
        let utc = Utc {
            alignment: 200,
            ..Utc::default()
        };
        let resolver = Resolver::new();
        let mut cache = TwoDaCache::new(&resolver);

        let snapshot = utc.snapshot(&mut cache);
        assert_eq!(snapshot.alignment(), 100);
    }

    #[test]
    fn one_projection_yields_diverging_race_labels_per_scope() {
        // Mod conflict scenario: same UTC bytes, two scopes whose
        // racialtypes.2da labels differ at the same row index. The
        // shared projection feeds two snapshots; each reports its
        // scope's resolved label.
        let utc = Utc {
            race_id: 6,
            ..Utc::default()
        };

        let vanilla_races = label_only_2da(&[(6, "Human")]);
        let mut vanilla_overrides = OverrideSource::new();
        add_2da_entry(&mut vanilla_overrides, "racialtypes", &vanilla_races);
        let vanilla_resolver =
            Resolver::new().with_source(ResolverSourceRef::Override(&vanilla_overrides));

        let mod_races = label_only_2da(&[(6, "Mandalorian")]);
        let mut mod_overrides = OverrideSource::new();
        add_2da_entry(&mut mod_overrides, "racialtypes", &mod_races);
        let mod_resolver = Resolver::new().with_source(ResolverSourceRef::Override(&mod_overrides));

        let projection = utc.project();
        let mut vanilla_cache = TwoDaCache::new(&vanilla_resolver);
        let mut mod_cache = TwoDaCache::new(&mod_resolver);

        let vanilla = projection.snapshot(&mut vanilla_cache);
        let modded = projection.snapshot(&mut mod_cache);

        assert_eq!(vanilla.race_label(), Some("Human"));
        assert_eq!(modded.race_label(), Some("Mandalorian"));
    }
}
