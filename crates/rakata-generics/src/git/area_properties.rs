//! Area-level properties and the map block, both single structs on the GIT root.

use rakata_formats::GffModel;

/// Area-level properties (music, ambient sound, stealth XP, fog).
///
/// This is a single `Struct` in the GIT root (field label `AreaProperties`).
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(EnvAudio, wire = i32, read_only_dead = "the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label", unexamined)]
pub struct GitAreaProperties {
    /// Unescapable flag (`Unescapable`).
    #[gff(Unescapable, unexamined)]
    pub unescapable: bool,
    /// Stealth XP maximum (`StealthXPMax`).
    #[gff(
        StealthXPMax,
        read_only_dead = "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        not_a_constant
    )]
    pub stealth_xp_max: u32,
    /// Current stealth XP count (`StealthXPCurrent`). Save-game state. Natively clamped by the engine to not exceed `StealthXPMax`.
    #[gff(
        StealthXPCurrent,
        read_only_dead = "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        not_a_constant
    )]
    pub stealth_xp_current: u32,
    /// Stealth XP loss per detection (`StealthXPLoss`).
    #[gff(
        StealthXPLoss,
        read_only_dead = "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        not_a_constant
    )]
    pub stealth_xp_loss: u32,
    /// Stealth XP enabled flag (`StealthXPEnabled`).
    #[gff(
        StealthXPEnabled,
        read_only_dead = "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        not_a_constant
    )]
    pub stealth_xp_enabled: bool,
    /// Transition pending flag (`TransPending`). Save-game state.
    #[gff(
        TransPending,
        read_only_dead = "written both here and at the GIT's top level, and only the top-level copy is ever consulted",
        not_a_constant
    )]
    pub trans_pending: bool,
    /// Pending transition next ID (`TransPendNextID`). Save-game state.
    #[gff(
        TransPendNextID,
        read_only_dead = "written both here and at the GIT's top level, and only the top-level copy is ever consulted",
        not_a_constant
    )]
    pub trans_pend_next_id: u8,
    /// Pending transition current ID (`TransPendCurrID`). Save-game state.
    #[gff(
        TransPendCurrID,
        read_only_dead = "written both here and at the GIT's top level, and only the top-level copy is ever consulted",
        not_a_constant
    )]
    pub trans_pend_curr_id: u8,
    /// Sun/fog color packed as RGBA (`SunFogColor`).
    #[gff(
        SunFogColor,
        read_only_dead = "the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held",
        not_a_constant
    )]
    pub sun_fog_color: u32,
    /// Music delay in ms (`MusicDelay`).
    #[gff(MusicDelay, constructed = 5000)]
    pub music_delay: i32,
    /// Daytime music track ID (`MusicDay`). References ambientmusic.2da.
    #[gff(MusicDay, constructed = 2)]
    pub music_day: i32,
    /// Night-time music track ID (`MusicNight`). References ambientmusic.2da.
    #[gff(MusicNight, constructed = 3)]
    pub music_night: i32,
    /// Battle music track ID (`MusicBattle`). References ambientmusic.2da.
    #[gff(MusicBattle, constructed = 1)]
    pub music_battle: i32,
    /// Daytime ambient sound ID (`AmbientSndDay`). References ambientsound.2da.
    #[gff(AmbientSndDay, constructed = 1)]
    pub ambient_snd_day: i32,
    /// Night-time ambient sound ID (`AmbientSndNight`). References ambientsound.2da.
    #[gff(AmbientSndNight, constructed = 2)]
    pub ambient_snd_night: i32,
    /// Daytime ambient sound volume (`AmbientSndDayVol`). Values outside 0-255 are truncated and wrapped to an 8-bit byte.
    #[gff(AmbientSndDayVol, constructed)]
    pub ambient_snd_day_vol: i32,
    /// Night-time ambient sound volume (`AmbientSndNitVol`). Values outside 0-255 are truncated and wrapped to an 8-bit byte.
    #[gff(AmbientSndNitVol, constructed)]
    pub ambient_snd_nit_vol: i32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::schema::{Absent, Resolution};
    use rakata_formats::GffStruct;

    /// `Default` against the constructor values the schema records.
    ///
    /// This table lives under `Git`'s `area_properties`, which is an `Option`
    /// defaulting to `None`, so the shared guard walking `Git::default()`
    /// finds nothing written at any of these paths and skips them all. Six
    /// `Constructed` entries sat here against a derived `Default` of zeroes
    /// and every run stayed green.
    #[test]
    fn default_matches_the_constructed_values_the_schema_records() {
        let mut written = GffStruct::new(0);
        GitAreaProperties::default().write_declared(&mut written);

        let mut checked = 0;
        for entry in GitAreaProperties::SCHEMA {
            let Absent::Resolves(Resolution::Constructed, declared, _) = entry.absent else {
                continue;
            };
            let field = written
                .field(entry.label.as_str())
                .unwrap_or_else(|| panic!("{} is declared and must be written", entry.label));
            assert_eq!(
                &declared.get(),
                field,
                "{}: the constructor holds one value and Default gives another",
                entry.label
            );
            checked += 1;
        }
        assert!(checked > 0, "no constructed entries reached");
    }
}
