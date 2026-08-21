//! Area-level properties and the map block, both single structs on the GIT root.

use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffStruct, GffValue,
};

use rakata_formats::gff::{get_bool, get_i32, get_u32, get_u8, upsert_field};
use rakata_formats::gff_label;

/// Area-level properties (music, ambient sound, stealth XP, fog).
///
/// This is a single `Struct` in the GIT root (field label `AreaProperties`).
#[derive(Debug, Clone, PartialEq)]
pub struct GitAreaProperties {
    /// Unescapable flag (`Unescapable`).
    pub unescapable: bool,
    /// Stealth XP maximum (`StealthXPMax`).
    pub stealth_xp_max: u32,
    /// Current stealth XP count (`StealthXPCurrent`). Save-game state. Natively clamped by the engine to not exceed `StealthXPMax`.
    pub stealth_xp_current: u32,
    /// Stealth XP loss per detection (`StealthXPLoss`).
    pub stealth_xp_loss: u32,
    /// Stealth XP enabled flag (`StealthXPEnabled`).
    pub stealth_xp_enabled: bool,
    /// Transition pending flag (`TransPending`). Save-game state.
    pub trans_pending: bool,
    /// Pending transition next ID (`TransPendNextID`). Save-game state.
    pub trans_pend_next_id: u8,
    /// Pending transition current ID (`TransPendCurrID`). Save-game state.
    pub trans_pend_curr_id: u8,
    /// Sun/fog color packed as RGBA (`SunFogColor`).
    pub sun_fog_color: u32,
    /// Music delay in ms (`MusicDelay`).
    pub music_delay: i32,
    /// Daytime music track ID (`MusicDay`). References ambientmusic.2da.
    pub music_day: i32,
    /// Night-time music track ID (`MusicNight`). References ambientmusic.2da.
    pub music_night: i32,
    /// Battle music track ID (`MusicBattle`). References ambientmusic.2da.
    pub music_battle: i32,
    /// Daytime ambient sound ID (`AmbientSndDay`). References ambientsound.2da.
    pub ambient_snd_day: i32,
    /// Night-time ambient sound ID (`AmbientSndNight`). References ambientsound.2da.
    pub ambient_snd_night: i32,
    /// Daytime ambient sound volume (`AmbientSndDayVol`). Values outside 0-255 are truncated and wrapped to an 8-bit byte.
    pub ambient_snd_day_vol: i32,
    /// Night-time ambient sound volume (`AmbientSndNitVol`). Values outside 0-255 are truncated and wrapped to an 8-bit byte.
    pub ambient_snd_nit_vol: i32,
}

impl Default for GitAreaProperties {
    /// The values the engine's own constructor pre-arms.
    ///
    /// Not a derived zero. The ambient-sound block carries over its
    /// constructed values when a field is absent, so a `GitAreaProperties`
    /// full of zeroes is an area the engine would never build: no music delay,
    /// and every track and ambient slot pointing at row 0 instead of the
    /// tracks the constructor selects.
    fn default() -> Self {
        Self {
            unescapable: false,
            stealth_xp_max: 0,
            stealth_xp_current: 0,
            stealth_xp_loss: 0,
            stealth_xp_enabled: false,
            trans_pending: false,
            trans_pend_next_id: 0,
            trans_pend_curr_id: 0,
            sun_fog_color: 0,
            music_delay: 5000,
            music_day: 2,
            music_night: 3,
            music_battle: 1,
            ambient_snd_day: 1,
            ambient_snd_night: 2,
            ambient_snd_day_vol: 0,
            ambient_snd_nit_vol: 0,
        }
    }
}

impl GitAreaProperties {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            unescapable: get_bool(s, "Unescapable").unwrap_or(false),
            stealth_xp_max: get_u32(s, "StealthXPMax").unwrap_or(0),
            stealth_xp_current: get_u32(s, "StealthXPCurrent").unwrap_or(0),
            stealth_xp_loss: get_u32(s, "StealthXPLoss").unwrap_or(0),
            stealth_xp_enabled: get_bool(s, "StealthXPEnabled").unwrap_or(false),
            trans_pending: get_bool(s, "TransPending").unwrap_or(false),
            trans_pend_next_id: get_u8(s, "TransPendNextID").unwrap_or(0),
            trans_pend_curr_id: get_u8(s, "TransPendCurrID").unwrap_or(0),
            sun_fog_color: get_u32(s, "SunFogColor").unwrap_or(0),
            music_delay: get_i32(s, "MusicDelay").unwrap_or(5000),
            music_day: get_i32(s, "MusicDay").unwrap_or(2),
            music_night: get_i32(s, "MusicNight").unwrap_or(3),
            music_battle: get_i32(s, "MusicBattle").unwrap_or(1),
            ambient_snd_day: get_i32(s, "AmbientSndDay").unwrap_or(1),
            ambient_snd_night: get_i32(s, "AmbientSndNight").unwrap_or(2),
            ambient_snd_day_vol: get_i32(s, "AmbientSndDayVol").unwrap_or(0),
            ambient_snd_nit_vol: get_i32(s, "AmbientSndNitVol").unwrap_or(0),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(
            &mut s,
            gff_label!("Unescapable"),
            GffValue::UInt8(u8::from(self.unescapable)),
        );
        upsert_field(
            &mut s,
            gff_label!("StealthXPMax"),
            GffValue::UInt32(self.stealth_xp_max),
        );
        upsert_field(
            &mut s,
            gff_label!("StealthXPCurrent"),
            GffValue::UInt32(self.stealth_xp_current),
        );
        upsert_field(
            &mut s,
            gff_label!("StealthXPLoss"),
            GffValue::UInt32(self.stealth_xp_loss),
        );
        upsert_field(
            &mut s,
            gff_label!("StealthXPEnabled"),
            GffValue::UInt8(u8::from(self.stealth_xp_enabled)),
        );
        upsert_field(
            &mut s,
            gff_label!("TransPending"),
            GffValue::UInt8(u8::from(self.trans_pending)),
        );
        upsert_field(
            &mut s,
            gff_label!("TransPendNextID"),
            GffValue::UInt8(self.trans_pend_next_id),
        );
        upsert_field(
            &mut s,
            gff_label!("TransPendCurrID"),
            GffValue::UInt8(self.trans_pend_curr_id),
        );
        upsert_field(
            &mut s,
            gff_label!("SunFogColor"),
            GffValue::UInt32(self.sun_fog_color),
        );
        upsert_field(
            &mut s,
            gff_label!("MusicDelay"),
            GffValue::Int32(self.music_delay),
        );
        upsert_field(
            &mut s,
            gff_label!("MusicDay"),
            GffValue::Int32(self.music_day),
        );
        upsert_field(
            &mut s,
            gff_label!("MusicNight"),
            GffValue::Int32(self.music_night),
        );
        upsert_field(
            &mut s,
            gff_label!("MusicBattle"),
            GffValue::Int32(self.music_battle),
        );
        upsert_field(
            &mut s,
            gff_label!("AmbientSndDay"),
            GffValue::Int32(self.ambient_snd_day),
        );
        upsert_field(
            &mut s,
            gff_label!("AmbientSndNight"),
            GffValue::Int32(self.ambient_snd_night),
        );
        upsert_field(
            &mut s,
            gff_label!("AmbientSndDayVol"),
            GffValue::Int32(self.ambient_snd_day_vol),
        );
        upsert_field(
            &mut s,
            gff_label!("AmbientSndNitVol"),
            GffValue::Int32(self.ambient_snd_nit_vol),
        );
        s
    }
}

/// GIT `AreaProperties` struct child schema.
pub(crate) static AREA_PROPERTIES_CHILDREN: &[FieldSchema] = &[
    // Dead, and the strongest negative in the GIT set. Not "no reader was
    // found" but "there is nowhere else it could be read from": the
    // "EnvAudio" string occurs once in the executable with one
    // cross-reference, and that reference is ARE's per-room reader. A
    // different field that happens to share the label, not this one.
    FieldSchema {
        label: "EnvAudio",
        expected_type: GffType::Int32,
        life: FieldLife::ReadOnlyDead(
            "the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Unescapable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "StealthXPMax",
        expected_type: GffType::UInt32,
        life: FieldLife::ReadOnlyDead(
            "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "StealthXPCurrent",
        expected_type: GffType::UInt32,
        life: FieldLife::ReadOnlyDead(
            "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "StealthXPLoss",
        expected_type: GffType::UInt32,
        life: FieldLife::ReadOnlyDead(
            "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "StealthXPEnabled",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TransPending",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "written both here and at the GIT's top level, and only the top-level copy is ever consulted",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: written both here and at the GIT's top level, and only the top-level copy is ever consulted"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TransPendNextID",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "written both here and at the GIT's top level, and only the top-level copy is ever consulted",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: written both here and at the GIT's top level, and only the top-level copy is ever consulted"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TransPendCurrID",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "written both here and at the GIT's top level, and only the top-level copy is ever consulted",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: written both here and at the GIT's top level, and only the top-level copy is ever consulted"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SunFogColor",
        expected_type: GffType::UInt32,
        life: FieldLife::ReadOnlyDead(
            "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    // --- Ambient sound fields (CSWSAmbientSound::Load) ---
    FieldSchema {
        label: "MusicDelay",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(5000),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MusicDay",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(2),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MusicNight",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(3),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MusicBattle",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(1),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AmbientSndDay",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(1),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AmbientSndNight",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(2),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AmbientSndDayVol",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(0),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AmbientSndNitVol",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(0),
            DocCitation::new("git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// GIT `AreaMap` struct child schema. Save-game only.
pub(crate) static AREA_MAP_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "AreaMapResX",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AreaMapResY",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AreaMapDataSize",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AreaMapData",
        expected_type: GffType::Binary,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff_schema::AbsentDefault;

    /// `Default` against the constructor values the schema records.
    ///
    /// This table lives under `Git`'s `area_properties`, which is an `Option`
    /// defaulting to `None`, so the shared guard walking `Git::default()`
    /// finds nothing written at any of these paths and skips them all. Six
    /// `Constructed` entries sat here against a derived `Default` of zeroes
    /// and every run stayed green.
    #[test]
    fn default_matches_the_constructed_values_the_schema_records() {
        let written = GitAreaProperties::default().to_gff_struct();

        let mut checked = 0;
        for entry in AREA_PROPERTIES_CHILDREN {
            let AbsentDefault::Constructed(declared, _) = entry.absent else {
                continue;
            };
            let field = written
                .field(entry.label)
                .unwrap_or_else(|| panic!("{} is declared and must be written", entry.label));
            assert!(
                declared.matches(field),
                "{}: constructor holds {declared:?}, Default gives {field:?}",
                entry.label
            );
            checked += 1;
        }
        assert!(checked > 0, "no Constructed entries reached");
    }
}
