//! Sound placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{GffModel, GffStruct};

use crate::shared::ObjectId;
use crate::uts::UtsSound;

/// The part of a `sound` entry that is what every sound entry carries, whichever form it takes.
///
/// Both arms flatten it and the list's element is it, so the labels here
/// are one declaration reached from both forms rather than two copies.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct GitSoundCommon {
    /// Generated type (`GeneratedType`). Values > 255 are truncated and wrapped to an 8-bit byte on save by the engine.
    #[gff(GeneratedType, unexamined)]
    pub generated_type: u32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    /// Runtime object id (`ObjectId`), which only a saved form carries.
    ///
    /// The area-level dispatcher reads it once per element ahead of the
    /// static-versus-saved branch, so the engine reads it on both forms and
    /// the liveness below is right. What it does not do is author it: every
    /// element the engine saves carries one and no element the toolset shipped
    /// does. Held as the absence so writing a static placement back does not
    /// invent a runtime id for it.
    #[gff(ObjectId, stamped = ObjectId::INVALID, optional = ObjectId)]
    pub object_id: Option<ObjectId>,
    /// X position (`XPosition`).
    #[gff(XPosition, unexamined)]
    pub x_position: f32,
    /// Y position (`YPosition`).
    #[gff(YPosition, unexamined)]
    pub y_position: f32,
    /// Z position (`ZPosition`).
    #[gff(ZPosition, unexamined)]
    pub z_position: f32,
}

/// A sound instance placed in the area (struct type 6).
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
pub struct GitSound {
    /// The block both forms carry, which the list declares as its element.
    ///
    /// No `#[gff]`: the arm contributes its parts to the split, and the
    /// element is this block, so declaring it here too would make one label
    /// two declarations. The arm's own codec reads and writes it.
    pub common: GitSoundCommon,
    /// Template resref (`TemplateResRef`).
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
}

// =========================================================================
// The saved form
// =========================================================================

// Sound emitters as stored inside a save game.
//
// A static `.git` sound is a placement referencing a `.uts`. A savegame
// sound carries the whole emitter inline: its playlist, its timing, and
// whether it is currently active.
//
// A sound has a position but no orientation, which is the one place the
// saved object types diverge from every other list. The engine writes
// `XPosition` / `YPosition` / `ZPosition` and nothing else.
//
// ## What is not modelled
//
// `ActionList`, `VarTable` and `SWVarTable` are live runtime state whose
// layouts are only partly audited, and they are skipped for the same reason
// [`SavedCreature`](crate::git::creature::SavedCreature) skips them.

/// A sound emitter as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
pub struct SavedSound {
    /// The block both forms carry, which the list declares as its element.
    ///
    /// No `#[gff]`: the arm contributes its parts to the split, and the
    /// element is this block, so declaring it here too would make one label
    /// two declarations. The arm's own codec reads and writes it.
    pub common: GitSoundCommon,
    /// Currently emitting (`Active`).
    #[gff(Active, unexamined)]
    pub active: bool,
    /// Accepts scripted commands (`Commandable`), written and never read back.
    ///
    /// One of the base-object labels `CSWSObject::LoadObjectState` reads, and
    /// `LoadSounds` is the only dispatcher that never calls it. So a sound is
    /// the one owner where the save writer emits this and no load path on
    /// either branch looks for it.
    #[gff(
        Commandable,
        write_only_dead = "CSWSObject::LoadObjectState is what reads this label and LoadSounds is the only area-level dispatcher that never calls it, so neither branch of a sound's load reaches the read; the save writer emits it on every saved sound regardless",
        unexamined
    )]
    pub commandable: bool,
    /// Plays without gaps between entries (`Continuous`).
    #[gff(Continuous, unexamined)]
    pub continuous: bool,
    /// Fixed pitch variance (`FixedVariance`).
    #[gff(FixedVariance, unexamined)]
    pub fixed_variance: f32,
    /// Hour mask the emitter is awake for (`Hours`).
    #[gff(Hours, unexamined)]
    pub hours: u32,
    /// Gap between plays, in milliseconds (`Interval`).
    #[gff(Interval, unexamined)]
    pub interval: u32,
    /// Random variance added to the gap (`IntervalVrtn`).
    #[gff(IntervalVrtn, unexamined)]
    pub interval_variation: u32,
    /// Restarts the playlist when it ends (`Looping`).
    #[gff(Looping, unexamined)]
    pub looping: bool,
    /// Distance at which the sound is inaudible (`MaxDistance`).
    #[gff(MaxDistance, unexamined)]
    pub max_distance: f32,
    /// Distance at which attenuation starts (`MinDistance`).
    #[gff(MinDistance, unexamined)]
    pub min_distance: f32,
    /// Random pitch variance (`PitchVariation`).
    #[gff(PitchVariation, unexamined)]
    pub pitch_variation: f32,
    /// Attenuates with distance (`Positional`).
    #[gff(Positional, unexamined)]
    pub positional: bool,
    /// Shuffles the playlist (`Random`).
    #[gff(Random, unexamined)]
    pub random: bool,
    /// Moves the emitter between plays (`RandomPosition`).
    #[gff(RandomPosition, unexamined)]
    pub random_position: bool,
    /// Random reposition range along X (`RandomRangeX`).
    #[gff(RandomRangeX, unexamined)]
    pub random_range_x: f32,
    /// Random reposition range along Y (`RandomRangeY`).
    #[gff(RandomRangeY, unexamined)]
    pub random_range_y: f32,
    /// Playlist entries (`Sounds`). The element shape matches a `.uts`
    /// entry, so this reuses [`UtsSound`].
    /// Every element is struct id `0` rather than its index.
    #[gff(Sounds, unexamined, list = UtsSound, element_id = 0)]
    pub sounds: Vec<UtsSound>,
    /// Object tag (`Tag`).
    #[gff(Tag, unexamined)]
    pub tag: String,
    /// Repeat count (`Times`).
    #[gff(Times, unexamined)]
    pub times: u8,
    /// Volume (`Volume`).
    #[gff(Volume, unexamined)]
    pub volume: u8,
    /// Random volume variance (`VolumeVrtn`).
    #[gff(VolumeVrtn, unexamined)]
    pub volume_variation: u8,
}

impl GitSound {
    /// Reads one element, with the block the list declares as its element.
    pub fn read_element(structure: &GffStruct) -> Self {
        Self {
            common: GitSoundCommon::read_declared(structure),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one element, the common block included.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        self.common.write_declared(structure);
    }
}

impl SavedSound {
    /// Reads one element, with the block the list declares as its element.
    pub fn read_element(structure: &GffStruct) -> Self {
        Self {
            common: GitSoundCommon::read_declared(structure),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one element, the common block included.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        self.common.write_declared(structure);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One value written into an element struct carrying the list's own id.
    macro_rules! written {
        ($value:expr, $id:expr) => {{
            let mut element = GffStruct::new($id);
            $value.write_element(&mut element);
            element
        }};
    }
    use rakata_core::ResRef;

    fn sample() -> SavedSound {
        SavedSound {
            tag: "amb_wind".to_string(),
            common: GitSoundCommon {
                x_position: 8.0,
                object_id: Some(ObjectId::new(0x8000_0004)),
                ..GitSoundCommon::default()
            },
            active: true,
            looping: true,
            positional: true,
            sounds: vec![
                UtsSound {
                    sound: ResRef::new("as_wind_01").expect("valid resref"),
                },
                UtsSound {
                    sound: ResRef::new("as_wind_02").expect("valid resref"),
                },
            ],
            interval: 4000,
            volume: 90,
            min_distance: 1.0,
            max_distance: 30.0,
            ..SavedSound::default()
        }
    }

    #[test]
    fn round_trips_through_a_list_element() {
        let sound = sample();

        let parsed = SavedSound::read_element(&written!(sound, 0));

        assert_eq!(parsed, sound);
    }

    #[test]
    fn carries_a_position_but_no_orientation() {
        // Sounds are the one saved list with no orientation fields at all.
        let written = written!(sample(), 0);

        assert!(written.field("XPosition").is_some());
        assert!(written.field("XOrientation").is_none());
        assert!(written.field("YOrientation").is_none());
        assert!(written.field("ZOrientation").is_none());
    }
}
