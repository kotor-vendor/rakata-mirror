//! `savenfo.res` (`NFO `), the save folder's load-menu metadata.
//!
//! **Scaffolding.** This is written plainly, by hand, as the reference output
//! the field macro is built against, and it is deleted once the macro can
//! regenerate it. Every constant here is restated from its schema entry
//! immediately below it, which is the duplication the macro exists to remove.
//! Do not invest in keeping the two halves honest; that is the problem being
//! solved rather than one to solve here.
//!
//! ## `default()` is what the engine holds for a file omitting every label
//!
//! Not Rust's zeroes. The two readings are not equally valid with one merely
//! nicer: under this one, `Nfo::default().to_gff()` loads to the same state as
//! an empty file, and under the other it does not, because an absent
//! `SAVEGAMENAME` reads back as `"Old Save Game"` while an empty one reads
//! back empty. `nfo_default_equals_reading_an_empty_struct` is that
//! property as an assertion.
//!
//! Where the model can represent absence, `default()` represents it: an
//! absent `AUTOSAVEPARAMS` is `None` rather than a zeroed struct, matching an
//! engine that skips the whole nested read. Where it cannot, `default()`
//! carries the substitute, which is why `save_name` is a `String` holding
//! `"Old Save Game"` and not an empty one.
//!
//! Field-by-field absent-value findings are on
//! `docs/src/formats/save/savenfo.md` under "Absent-value behaviour".

use rakata_core::ResRef;
use rakata_formats::gff::{
    get_i32, get_resref, get_string, get_u16, get_u32, get_u8, upsert_field,
};
use rakata_formats::gff_schema::{
    AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
};
use rakata_formats::{GffStruct, GffValue};

/// The six downloadable-content slot labels, in the order the engine reads.
const LIVE_LABELS: [&str; 6] = ["LIVE1", "LIVE2", "LIVE3", "LIVE4", "LIVE5", "LIVE6"];

/// The portrait labels the list-UI read actually touches.
///
/// The write side emits one per active party member; this read is capped at
/// three regardless of party size, so three is what the view models.
const PORTRAIT_LABELS: [&str; 3] = ["PORTRAIT0", "PORTRAIT1", "PORTRAIT2"];

/// The six `MOVIE<n>` labels inside `AUTOSAVEPARAMS`.
const MOVIE_LABELS: [&str; 6] = ["MOVIE1", "MOVIE2", "MOVIE3", "MOVIE4", "MOVIE5", "MOVIE6"];

/// A save's load-menu metadata block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nfo {
    /// `SAVEGAMENAME`. `"Old Save Game"` when the label is absent, empty when
    /// it is present and empty: two states with two answers.
    pub save_name: String,
    /// `AREANAME`, the localized display name of the current area.
    pub area_name: String,
    /// `LASTMODULE`, the module the engine restores first.
    pub last_module: String,
    /// `TIMEPLAYED`, in seconds.
    pub time_played: u32,
    /// `CHEATUSED`, mirroring the party table's cheat flag.
    pub cheat_used: u8,
    /// `GAMEPLAYHINT`, a loading-screen hint index.
    pub gameplay_hint: u8,
    /// `STORYHINT`, a loading-screen hint index.
    pub story_hint: u8,
    /// `LIVECONTENT`, a bitmask over the six `LIVE<n>` slots.
    pub live_content: u8,
    /// `LIVE1` through `LIVE6`, the downloadable-content slot names.
    pub live: [String; 6],
    /// `PCAUTOSAVE`. Present and `1` marks the file as an autosave.
    pub pc_autosave: u8,
    /// `REBOOTAUTOSAVE`. Read by the slot parser and written by nothing in
    /// this build, so contractually `0` on every load.
    pub reboot_autosave: u8,
    /// `SCREENSHOT`, a `load_<module>` resref standing in for a thumbnail.
    pub screenshot: String,
    /// `PORTRAIT0` through `PORTRAIT2`.
    pub portraits: [ResRef; 3],
    /// `AUTOSAVEPARAMS`, the in-flight module transition an autosave preserves.
    ///
    /// `None` when the label is absent, which is what the engine does with it:
    /// the whole nested read is skipped rather than defaulted field by field.
    pub autosave_params: Option<NfoAutosaveParams>,
}

/// The pending module transition an autosave captures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NfoAutosaveParams {
    /// `LOADMUSIC`, the destination's loading-screen music resref.
    pub load_music: String,
    /// `STARTWAYPOINT`, the arrival waypoint tag.
    pub start_waypoint: String,
    /// `MOVIE1` through `MOVIE6`, drained from the pending movie queue.
    pub movies: [String; 6],
    /// `TIME_YEAR`, the destination module's `start_year`.
    pub time_year: u32,
    /// `TIME_MONTH`.
    pub time_month: u8,
    /// `TIME_DAY`.
    pub time_day: u8,
    /// `TIME_HOUR`.
    pub time_hour: u8,
    /// `TIME_MINUTE`.
    pub time_minute: u16,
    /// `TIME_SECOND`.
    pub time_second: u16,
    /// `TIME_MILLISECOND`.
    pub time_millisecond: u16,
    /// `TIME_PAUSEDAY`, the paused-day half of the world timer snapshot.
    pub time_pause_day: u32,
    /// `TIME_PAUSETIME`, the paused-time half.
    pub time_pause_time: u32,
    /// `STATUSSUMMARY`, absent when the nested struct is not there.
    pub status_summary: Option<NfoStatusSummary>,
}

/// Gameplay deltas accumulated since the last loading screen.
///
/// `Default` is derived rather than written out, and that is not a departure
/// from the rule the other two follow. Every one of these fifteen is a pure
/// skip onto the constructor's zeroing loop, so the audited absent-value and
/// Rust's zero are the same number for all of them. Where they diverge, as on
/// `Nfo::save_name`, the impl is written by hand.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NfoStatusSummary {
    /// `CREDITS` gained since the popup last displayed.
    pub credits: i32,
    /// `XP` gained since the popup last displayed.
    pub xp: i32,
    /// `STEALTHXP` gained since the popup last displayed.
    pub stealth_xp: i32,
    /// `CREDITSNET`, set when credits moved in both directions.
    pub credits_net: u8,
    /// `LIGHTSHIFT`, an alignment-shift delta.
    pub light_shift: u8,
    /// `DARKSHIFT`, an alignment-shift delta.
    pub dark_shift: u8,
    /// `DISPLAYSPENDING`.
    pub display_spending: u8,
    /// `ITEMRECEIVED`.
    pub item_received: u8,
    /// `ITEMLOST`.
    pub item_lost: u8,
    /// `JOURNAL`.
    pub journal: u8,
    /// `SOUNDPENDING`.
    pub sound_pending: u8,
    /// `LEVELUPSOUND`.
    pub level_up_sound: u8,
    /// `NEWQUESTSOUND`.
    pub new_quest_sound: u8,
    /// `COMPLETESOUND`.
    pub complete_sound: u8,
    /// `SUPPRESSED`, a countdown that drops incoming events while positive.
    pub suppressed: i32,
}

impl Default for Nfo {
    fn default() -> Self {
        Self {
            save_name: "Old Save Game".to_owned(),
            area_name: String::new(),
            last_module: String::new(),
            time_played: 0,
            cheat_used: 0,
            gameplay_hint: 0,
            story_hint: 0,
            live_content: 0,
            live: core::array::from_fn(|_| String::new()),
            pc_autosave: 0,
            reboot_autosave: 0,
            screenshot: String::new(),
            portraits: core::array::from_fn(|_| ResRef::blank()),
            autosave_params: None,
        }
    }
}

impl Default for NfoAutosaveParams {
    fn default() -> Self {
        Self {
            load_music: String::new(),
            start_waypoint: String::new(),
            movies: core::array::from_fn(|_| String::new()),
            time_year: 0,
            time_month: 0,
            time_day: 0,
            time_hour: 0,
            time_minute: 0,
            time_second: 0,
            time_millisecond: 0,
            time_pause_day: 0,
            time_pause_time: 0,
            status_summary: None,
        }
    }
}

impl Nfo {
    /// Projects a `savenfo.res` root struct.
    ///
    /// Infallible: every label is optional and every absence has an audited
    /// answer, so there is nothing for a caller to handle.
    pub fn from_gff(root: &GffStruct) -> Self {
        Self {
            save_name: get_string(root, "SAVEGAMENAME")
                .unwrap_or_else(|| "Old Save Game".to_owned()),
            area_name: get_string(root, "AREANAME").unwrap_or_default(),
            last_module: get_string(root, "LASTMODULE").unwrap_or_default(),
            time_played: get_u32(root, "TIMEPLAYED").unwrap_or(0),
            cheat_used: get_u8(root, "CHEATUSED").unwrap_or(0),
            gameplay_hint: get_u8(root, "GAMEPLAYHINT").unwrap_or(0),
            story_hint: get_u8(root, "STORYHINT").unwrap_or(0),
            live_content: get_u8(root, "LIVECONTENT").unwrap_or(0),
            live: core::array::from_fn(|i| get_string(root, LIVE_LABELS[i]).unwrap_or_default()),
            pc_autosave: get_u8(root, "PCAUTOSAVE").unwrap_or(0),
            reboot_autosave: get_u8(root, "REBOOTAUTOSAVE").unwrap_or(0),
            screenshot: get_string(root, "SCREENSHOT").unwrap_or_default(),
            portraits: core::array::from_fn(|i| {
                get_resref(root, PORTRAIT_LABELS[i]).unwrap_or_else(ResRef::blank)
            }),
            autosave_params: match root.field("AUTOSAVEPARAMS") {
                Some(GffValue::Struct(inner)) => Some(NfoAutosaveParams::from_gff(inner)),
                _ => None,
            },
        }
    }

    /// Builds a `savenfo.res` root struct.
    ///
    /// Emits every modelled field. These three views omit nothing: no corpus
    /// baseline exists for the sidecars to measure an omission against, and
    /// writing everything is the fail-safe direction.
    pub fn to_gff(&self) -> GffStruct {
        let mut root = GffStruct::new(-1);
        upsert_field(
            &mut root,
            "SAVEGAMENAME",
            GffValue::String(self.save_name.clone()),
        );
        upsert_field(
            &mut root,
            "AREANAME",
            GffValue::String(self.area_name.clone()),
        );
        upsert_field(
            &mut root,
            "LASTMODULE",
            GffValue::String(self.last_module.clone()),
        );
        upsert_field(&mut root, "TIMEPLAYED", GffValue::UInt32(self.time_played));
        upsert_field(&mut root, "CHEATUSED", GffValue::UInt8(self.cheat_used));
        upsert_field(
            &mut root,
            "GAMEPLAYHINT",
            GffValue::UInt8(self.gameplay_hint),
        );
        upsert_field(&mut root, "STORYHINT", GffValue::UInt8(self.story_hint));
        upsert_field(&mut root, "LIVECONTENT", GffValue::UInt8(self.live_content));
        for (index, label) in LIVE_LABELS.iter().enumerate() {
            upsert_field(&mut root, label, GffValue::String(self.live[index].clone()));
        }
        upsert_field(&mut root, "PCAUTOSAVE", GffValue::UInt8(self.pc_autosave));
        upsert_field(
            &mut root,
            "REBOOTAUTOSAVE",
            GffValue::UInt8(self.reboot_autosave),
        );
        upsert_field(
            &mut root,
            "SCREENSHOT",
            GffValue::String(self.screenshot.clone()),
        );
        for (index, label) in PORTRAIT_LABELS.iter().enumerate() {
            upsert_field(&mut root, label, GffValue::ResRef(self.portraits[index]));
        }
        if let Some(params) = &self.autosave_params {
            upsert_field(
                &mut root,
                "AUTOSAVEPARAMS",
                GffValue::Struct(Box::new(params.to_gff())),
            );
        }
        root
    }
}

impl NfoAutosaveParams {
    /// Projects an `AUTOSAVEPARAMS` struct.
    pub fn from_gff(root: &GffStruct) -> Self {
        Self {
            load_music: get_string(root, "LOADMUSIC").unwrap_or_default(),
            start_waypoint: get_string(root, "STARTWAYPOINT").unwrap_or_default(),
            movies: core::array::from_fn(|i| get_string(root, MOVIE_LABELS[i]).unwrap_or_default()),
            time_year: get_u32(root, "TIME_YEAR").unwrap_or(0),
            time_month: get_u8(root, "TIME_MONTH").unwrap_or(0),
            time_day: get_u8(root, "TIME_DAY").unwrap_or(0),
            time_hour: get_u8(root, "TIME_HOUR").unwrap_or(0),
            time_minute: get_u16(root, "TIME_MINUTE").unwrap_or(0),
            time_second: get_u16(root, "TIME_SECOND").unwrap_or(0),
            time_millisecond: get_u16(root, "TIME_MILLISECOND").unwrap_or(0),
            time_pause_day: get_u32(root, "TIME_PAUSEDAY").unwrap_or(0),
            time_pause_time: get_u32(root, "TIME_PAUSETIME").unwrap_or(0),
            status_summary: match root.field("STATUSSUMMARY") {
                Some(GffValue::Struct(inner)) => Some(NfoStatusSummary::from_gff(inner)),
                _ => None,
            },
        }
    }

    /// Builds an `AUTOSAVEPARAMS` struct.
    pub fn to_gff(&self) -> GffStruct {
        let mut root = GffStruct::new(0);
        upsert_field(
            &mut root,
            "LOADMUSIC",
            GffValue::String(self.load_music.clone()),
        );
        upsert_field(
            &mut root,
            "STARTWAYPOINT",
            GffValue::String(self.start_waypoint.clone()),
        );
        for (index, label) in MOVIE_LABELS.iter().enumerate() {
            upsert_field(
                &mut root,
                label,
                GffValue::String(self.movies[index].clone()),
            );
        }
        upsert_field(&mut root, "TIME_YEAR", GffValue::UInt32(self.time_year));
        upsert_field(&mut root, "TIME_MONTH", GffValue::UInt8(self.time_month));
        upsert_field(&mut root, "TIME_DAY", GffValue::UInt8(self.time_day));
        upsert_field(&mut root, "TIME_HOUR", GffValue::UInt8(self.time_hour));
        upsert_field(&mut root, "TIME_MINUTE", GffValue::UInt16(self.time_minute));
        upsert_field(&mut root, "TIME_SECOND", GffValue::UInt16(self.time_second));
        upsert_field(
            &mut root,
            "TIME_MILLISECOND",
            GffValue::UInt16(self.time_millisecond),
        );
        upsert_field(
            &mut root,
            "TIME_PAUSEDAY",
            GffValue::UInt32(self.time_pause_day),
        );
        upsert_field(
            &mut root,
            "TIME_PAUSETIME",
            GffValue::UInt32(self.time_pause_time),
        );
        if let Some(summary) = &self.status_summary {
            upsert_field(
                &mut root,
                "STATUSSUMMARY",
                GffValue::Struct(Box::new(summary.to_gff())),
            );
        }
        root
    }
}

impl NfoStatusSummary {
    /// Projects a `STATUSSUMMARY` struct.
    pub fn from_gff(root: &GffStruct) -> Self {
        Self {
            credits: get_i32(root, "CREDITS").unwrap_or(0),
            xp: get_i32(root, "XP").unwrap_or(0),
            stealth_xp: get_i32(root, "STEALTHXP").unwrap_or(0),
            credits_net: get_u8(root, "CREDITSNET").unwrap_or(0),
            light_shift: get_u8(root, "LIGHTSHIFT").unwrap_or(0),
            dark_shift: get_u8(root, "DARKSHIFT").unwrap_or(0),
            display_spending: get_u8(root, "DISPLAYSPENDING").unwrap_or(0),
            item_received: get_u8(root, "ITEMRECEIVED").unwrap_or(0),
            item_lost: get_u8(root, "ITEMLOST").unwrap_or(0),
            journal: get_u8(root, "JOURNAL").unwrap_or(0),
            sound_pending: get_u8(root, "SOUNDPENDING").unwrap_or(0),
            level_up_sound: get_u8(root, "LEVELUPSOUND").unwrap_or(0),
            new_quest_sound: get_u8(root, "NEWQUESTSOUND").unwrap_or(0),
            complete_sound: get_u8(root, "COMPLETESOUND").unwrap_or(0),
            suppressed: get_i32(root, "SUPPRESSED").unwrap_or(0),
        }
    }

    /// Builds a `STATUSSUMMARY` struct.
    pub fn to_gff(&self) -> GffStruct {
        let mut root = GffStruct::new(0);
        upsert_field(&mut root, "CREDITS", GffValue::Int32(self.credits));
        upsert_field(&mut root, "XP", GffValue::Int32(self.xp));
        upsert_field(&mut root, "STEALTHXP", GffValue::Int32(self.stealth_xp));
        upsert_field(&mut root, "CREDITSNET", GffValue::UInt8(self.credits_net));
        upsert_field(&mut root, "LIGHTSHIFT", GffValue::UInt8(self.light_shift));
        upsert_field(&mut root, "DARKSHIFT", GffValue::UInt8(self.dark_shift));
        upsert_field(
            &mut root,
            "DISPLAYSPENDING",
            GffValue::UInt8(self.display_spending),
        );
        upsert_field(
            &mut root,
            "ITEMRECEIVED",
            GffValue::UInt8(self.item_received),
        );
        upsert_field(&mut root, "ITEMLOST", GffValue::UInt8(self.item_lost));
        upsert_field(&mut root, "JOURNAL", GffValue::UInt8(self.journal));
        upsert_field(
            &mut root,
            "SOUNDPENDING",
            GffValue::UInt8(self.sound_pending),
        );
        upsert_field(
            &mut root,
            "LEVELUPSOUND",
            GffValue::UInt8(self.level_up_sound),
        );
        upsert_field(
            &mut root,
            "NEWQUESTSOUND",
            GffValue::UInt8(self.new_quest_sound),
        );
        upsert_field(
            &mut root,
            "COMPLETESOUND",
            GffValue::UInt8(self.complete_sound),
        );
        upsert_field(&mut root, "SUPPRESSED", GffValue::Int32(self.suppressed));
        root
    }
}

/// `STATUSSUMMARY`'s fifteen fields.
static STATUS_SUMMARY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "CREDITS",
        expected_type: GffType::Int32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XP",
        expected_type: GffType::Int32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "STEALTHXP",
        expected_type: GffType::Int32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "CREDITSNET",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIGHTSHIFT",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "DARKSHIFT",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "DISPLAYSPENDING",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ITEMRECEIVED",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ITEMLOST",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "JOURNAL",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "SOUNDPENDING",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LEVELUPSOUND",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "NEWQUESTSOUND",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "COMPLETESOUND",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "SUPPRESSED",
        expected_type: GffType::Int32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: folded in by UpdateStatus and drained by ShowStatusSummary",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Int32(0),
            DocCitation::new(
                "savenfo.md: every STATUSSUMMARY field is a pure skip read with its own current value, and the constructor zeroing loop is what that resolves to",
            ),
        ),
        children: None,
        constraint: None,
    },
];

/// `AUTOSAVEPARAMS`' own fields, including the nested summary.
static AUTOSAVE_PARAMS_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "LOADMUSIC",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: the destination module loading-screen music resref",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "STARTWAYPOINT",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: the arrival waypoint tag for the pending transition",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MOVIE1",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: drained from the pending movie queue, one per slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MOVIE2",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: drained from the pending movie queue, one per slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MOVIE3",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: drained from the pending movie queue, one per slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MOVIE4",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: drained from the pending movie queue, one per slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MOVIE5",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: drained from the pending movie queue, one per slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MOVIE6",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: drained from the pending movie queue, one per slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: a pure skip inside AUTOSAVEPARAMS; Reset() sets all seven strings empty immediately before the read",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_YEAR",
        expected_type: GffType::UInt32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_MONTH",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_DAY",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_HOUR",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_MINUTE",
        expected_type: GffType::UInt16,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_SECOND",
        expected_type: GffType::UInt16,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_MILLISECOND",
        expected_type: GffType::UInt16,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_PAUSEDAY",
        expected_type: GffType::UInt32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIME_PAUSETIME",
        expected_type: GffType::UInt32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: part of the world-clock snapshot the autosave preserves",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0),
            DocCitation::new(
                "savenfo.md: all nine TIME_* fields read with a literal zero default, unlike their string siblings",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "STATUSSUMMARY",
        expected_type: GffType::Struct,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: a nested struct lookup gating CStatusSummary::LoadFromGFF",
        )),
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new(
            "savenfo.md: an absent STATUSSUMMARY means GetStructFromStruct finds nothing and LoadFromGFF is never called, so every field keeps the constructor zeroing",
        )),
        children: Some(STATUS_SUMMARY_CHILDREN),
        constraint: None,
    },
];

impl GffSchema for Nfo {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "SAVEGAMENAME",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text("Old Save Game"),
            DocCitation::new(
                "savenfo.md: the read defaults to empty, then LoadData inspects the found-flag and a genuinely absent label assigns the literal Old Save Game into the entry own name member",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AREANAME",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: read with a literal empty-string default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LASTMODULE",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: read with a literal empty-string default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TIMEPLAYED",
        expected_type: GffType::UInt32,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0),
            DocCitation::new(
                "savenfo.md: read with a literal zero default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "CHEATUSED",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: read with a literal zero default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "GAMEPLAYHINT",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: a pure skip, read with the destination member as its own default argument, which on a freshly constructed list entry is zero",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "STORYHINT",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: a pure skip, read with the destination member as its own default argument, which on a freshly constructed list entry is zero",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIVECONTENT",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: read with a literal zero default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIVE1",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read only when LIVECONTENT is non-zero, and the value discarded unless the content alias fails to resolve",
        )),
        required: false,
        absent: AbsentDefault::Provisional(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: what the read substitutes for an absent LIVE slot is unresolved; the default argument could not be confirmed and was left open rather than guessed",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIVE2",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read only when LIVECONTENT is non-zero, and the value discarded unless the content alias fails to resolve",
        )),
        required: false,
        absent: AbsentDefault::Provisional(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: what the read substitutes for an absent LIVE slot is unresolved; the default argument could not be confirmed and was left open rather than guessed",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIVE3",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read only when LIVECONTENT is non-zero, and the value discarded unless the content alias fails to resolve",
        )),
        required: false,
        absent: AbsentDefault::Provisional(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: what the read substitutes for an absent LIVE slot is unresolved; the default argument could not be confirmed and was left open rather than guessed",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIVE4",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read only when LIVECONTENT is non-zero, and the value discarded unless the content alias fails to resolve",
        )),
        required: false,
        absent: AbsentDefault::Provisional(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: what the read substitutes for an absent LIVE slot is unresolved; the default argument could not be confirmed and was left open rather than guessed",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIVE5",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read only when LIVECONTENT is non-zero, and the value discarded unless the content alias fails to resolve",
        )),
        required: false,
        absent: AbsentDefault::Provisional(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: what the read substitutes for an absent LIVE slot is unresolved; the default argument could not be confirmed and was left open rather than guessed",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LIVE6",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read only when LIVECONTENT is non-zero, and the value discarded unless the content alias fails to resolve",
        )),
        required: false,
        absent: AbsentDefault::Provisional(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: what the read substitutes for an absent LIVE slot is unresolved; the default argument could not be confirmed and was left open rather than guessed",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PCAUTOSAVE",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: read with a literal zero default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "REBOOTAUTOSAVE",
        expected_type: GffType::UInt8,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read unconditionally by the slot parser and written by nothing in this build, so contractually zero on every load",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new(
                "savenfo.md: read with a literal zero default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "SCREENSHOT",
        expected_type: GffType::String,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: read with a literal empty-string default by LoadData",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PORTRAIT0",
        expected_type: GffType::ResRef,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: LoadData reads exactly three portrait slots, each defaulting to an empty ResRef",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PORTRAIT1",
        expected_type: GffType::ResRef,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: LoadData reads exactly three portrait slots, each defaulting to an empty ResRef",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PORTRAIT2",
        expected_type: GffType::ResRef,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the list menu on every slot",
        )),
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text(""),
            DocCitation::new(
                "savenfo.md: LoadData reads exactly three portrait slots, each defaulting to an empty ResRef",
            ),
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AUTOSAVEPARAMS",
        expected_type: GffType::Struct,
        life: FieldLife::Live(DocCitation::new(
            "savenfo.md: read by the autosave continuation path rather than the list menu",
        )),
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new(
            "savenfo.md: LoadData never reads AUTOSAVEPARAMS; the autosave continuation path checks for the struct before calling LoadFromGFF, so an absent one skips the nested read entirely rather than defaulting field by field",
        )),
        children: Some(AUTOSAVE_PARAMS_CHILDREN),
        constraint: None,
    },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_formats::gff_schema::walk;
    use std::fs;

    const SAVES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn nfo_at(folder: &str) -> Nfo {
        let bytes = fs::read(format!("{SAVES}/{folder}/savenfo.res")).expect("fixture reads");
        let gff = rakata_formats::read_gff_from_bytes(&bytes).expect("fixture parses");
        Nfo::from_gff(&gff.root)
    }

    /// The `default()` ruling, stated as an assertion rather than a claim.
    ///
    /// `default()` is what the engine holds for a file omitting every label,
    /// so reading an empty struct has to land on the same value. Under Rust's
    /// zeroes it would not: an absent `SAVEGAMENAME` reads back as
    /// `"Old Save Game"` and a zeroed one as empty, so the two readings differ
    /// on a real field rather than being equivalent.
    ///
    /// **Expect this to go vacuous once the macro lands**, because both sides
    /// will be generated from the same absent-values and there will be nothing
    /// left for them to disagree about. That is the correct outcome and not a
    /// reason to keep the test alive artificially; it is
    /// `round_trip_symmetry` losing its subject, in miniature.
    #[test]
    fn nfo_default_equals_reading_an_empty_struct() {
        assert_eq!(Nfo::from_gff(&GffStruct::new(-1)), Nfo::default());
    }

    #[test]
    fn the_absent_name_is_the_engines_substitute_not_an_empty_string() {
        // The visible face of the ruling, and the one field where the two
        // readings of `default()` disagree.
        assert_eq!(Nfo::default().save_name, "Old Save Game");

        // Absent and present-but-empty are two states with two answers, so a
        // test asserting only the first would pass against a reader that
        // ignored the distinction.
        let mut present_and_empty = GffStruct::new(-1);
        present_and_empty.push_field("SAVEGAMENAME", GffValue::String(String::new()));
        assert_eq!(Nfo::from_gff(&present_and_empty).save_name, "");
    }

    #[test]
    fn an_absent_nested_struct_is_none_rather_than_a_zeroed_one() {
        // Where the model can represent absence it does, which is what the
        // engine does: the whole nested read is skipped.
        assert_eq!(Nfo::default().autosave_params, None);
        assert_eq!(
            NfoAutosaveParams::default().status_summary,
            None,
            "the same rule one level down"
        );
    }

    #[test]
    fn a_round_trip_preserves_a_populated_value() {
        let populated = Nfo {
            save_name: "Before Malak".to_owned(),
            area_name: "Taris - Hideout".to_owned(),
            last_module: "tar_m02aa".to_owned(),
            time_played: 3111,
            cheat_used: 1,
            gameplay_hint: 4,
            story_hint: 8,
            live_content: 0,
            live: core::array::from_fn(|i| format!("live{i}")),
            pc_autosave: 1,
            reboot_autosave: 0,
            screenshot: "load_tar_m02aa".to_owned(),
            portraits: core::array::from_fn(|_| ResRef::new("po_pmhc4").expect("valid resref")),
            autosave_params: Some(NfoAutosaveParams {
                load_music: "mus_loadscreen".to_owned(),
                start_waypoint: "unk41_sw41adb".to_owned(),
                movies: core::array::from_fn(|i| format!("movie{i}")),
                time_year: 7,
                time_month: 1,
                time_day: 2,
                time_hour: 3,
                time_minute: 4,
                time_second: 5,
                time_millisecond: 6,
                time_pause_day: 8,
                time_pause_time: 9,
                status_summary: Some(NfoStatusSummary {
                    credits: -12,
                    xp: 340,
                    suppressed: 2,
                    ..NfoStatusSummary::default()
                }),
            }),
        };

        assert_eq!(Nfo::from_gff(&populated.to_gff()), populated);
    }

    #[test]
    fn a_default_round_trips_too() {
        // The empty case separately, since the populated one above cannot
        // exercise the absent-struct branch of the writer.
        assert_eq!(Nfo::from_gff(&Nfo::default().to_gff()), Nfo::default());
    }

    #[test]
    fn the_committed_saves_read_back_what_they_carry() {
        let quicksave = nfo_at("000000 - QUICKSAVE");
        assert_eq!(quicksave.save_name, "QUICKSAVE");
        assert_eq!(quicksave.area_name, "Taris - Upper City South");
        assert_eq!(quicksave.time_played, 5718);
        assert_eq!(
            quicksave.autosave_params, None,
            "a quicksave carries no pending transition"
        );

        let autosave = nfo_at("000001 - AUTOSAVE");
        let params = autosave
            .autosave_params
            .as_ref()
            .expect("an autosave carries the transition it interrupted");
        assert_eq!(params.load_music, "mus_loadscreen");
        assert_eq!(params.start_waypoint, "unk41_sw41adb");
        assert!(params.status_summary.is_some());
        assert_eq!(
            autosave.save_name, "Old Save Game",
            "the autosave writer emits no SAVEGAMENAME, so the substitute is what a reader gets"
        );
    }

    #[test]
    fn every_schema_entry_cites_a_page_and_none_is_unexamined() {
        // The audit is what the derivation rests on, so a view arriving with
        // unexamined entries would be deriving from nothing.
        let mut examined = 0;
        for entry in walk(Nfo::schema()) {
            assert!(
                entry.field.absent.citation().is_some(),
                "{} has no citation",
                entry.path_string()
            );
            examined += 1;
        }
        assert_eq!(
            examined, 54,
            "21 root, 18 under AUTOSAVEPARAMS, 15 under STATUSSUMMARY"
        );
    }
}
