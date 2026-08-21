//! DLG (`.dlg`) typed generic wrapper.
//!
//! DLG resources are GFF-backed dialogue trees. The structure is a directed
//! graph of entry nodes (NPC lines) and reply nodes (PC choices), connected
//! by indexed links.
//!
//! ## Scope
//! - Typed access for conversation config, stunt list, and all node fields.
//! - Typed entry/reply node arrays with per-node text, scripts, camera, and
//!   animation data.
//! - Typed links (condition script + target index + display-inactive flag).
//! - Full serialization from scratch - all modeled fields are written
//!   explicitly without relying on source struct passthrough.
//!
//! ## Field Layout (simplified)
//! ```text
//! DLG root struct
//! +-- CameraModel / DelayEntry / DelayReply / Skippable / ConversationType
//! +-- EndConversation / EndConverAbort / ComputerType / AmbientTrack
//! +-- UnequipItems / UnequipHItem / AnimatedCut / OldHitCheck
//! +-- StartingList[]  (links -> EntryList by index)
//! +-- EntryList[]     (NPC lines, each with RepliesList[])
//! +-- ReplyList[]     (PC choices, each with EntriesList[])
//! `-- StuntList[]     (cutscene actor models)
//! ```
//!
//! ## Unmodelled fields
//!
//! Five labels vanilla `.dlg` files carry are not modelled here and are
//! dropped by a round trip: `NumWords`, `VO_ID`, `IsChild`, `Comment` and
//! `LinkComment`. None exists as a string in the executable, so no reader
//! can reach them and there is nothing to project. The evidence is in
//! `docs/src/internals/unread_fields.md`.

use std::io::{Cursor, Read, Write};

use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::GffLabel;
use rakata_formats::gff::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff_label;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

/// A link between dialogue nodes (condition + target index).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DlgLink {
    /// Condition script (`Active`). Empty resref means always active.
    pub active: ResRef,
    /// Target node index (`Index`) in the corresponding node array. Exceeding bounds causes fatal engine load failure.
    pub index: u32,
    /// Display-inactive flag (`DisplayInactive`). Only meaningful on
    /// entry->reply links; defaults to false for reply->entry links.
    ///
    /// Set, a reply whose `Active` condition fails is still shown to the
    /// player as a disabled option; clear, it is dropped from the list. No
    /// vanilla dialogue sets it, so shipped content always takes the drop
    /// branch, but it gates behaviour rather than being inert, so it is a
    /// capability a mod can reach for.
    pub display_inactive: bool,
}

impl DlgLink {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            active: get_resref(s, "Active").unwrap_or_default(),
            index: get_u32(s, "Index").unwrap_or(0),
            display_inactive: get_bool(s, "DisplayInactive").unwrap_or(false),
        }
    }

    fn to_gff_struct(&self, include_display_inactive: bool) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, gff_label!("Active"), GffValue::ResRef(self.active));
        upsert_field(&mut s, gff_label!("Index"), GffValue::UInt32(self.index));
        // Omitted because no vanilla dialogue and no save carries this
        // label, not because its value equals a constant. Those coincide here
        // and are different rules: the second would also drop the label out of
        // a file that set it explicitly at its default. The forty-six labels
        // omitted for the same reason are listed in `coverage`, keyed by
        // root-level label; this one is nested, so it stays a hand-written
        // conditional until that list can express a path.
        if include_display_inactive && self.display_inactive {
            upsert_field(
                &mut s,
                gff_label!("DisplayInactive"),
                GffValue::UInt8(u8::from(self.display_inactive)),
            );
        }
        s
    }
}

/// A per-node animation entry.
#[derive(Debug, Clone, PartialEq)]
pub struct DlgAnimation {
    /// Participant tag (`Participant`).
    pub participant: String,
    /// Animation ID (`Animation`).
    pub animation: u16,
}

impl DlgAnimation {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            participant: get_string(s, "Participant").unwrap_or_default(),
            animation: get_u16(s, "Animation").unwrap_or(0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(
            &mut s,
            gff_label!("Participant"),
            GffValue::String(self.participant.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("Animation"),
            GffValue::UInt16(self.animation),
        );
        s
    }
}

/// A cutscene stunt actor entry.
#[derive(Debug, Clone, PartialEq)]
pub struct DlgStunt {
    /// Participant tag (`Participant`).
    pub participant: String,
    /// Stunt model resref (`StuntModel`).
    pub stunt_model: ResRef,
}

impl DlgStunt {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            participant: get_string(s, "Participant").unwrap_or_default(),
            stunt_model: get_resref(s, "StuntModel").unwrap_or_default(),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(
            &mut s,
            gff_label!("Participant"),
            GffValue::String(self.participant.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("StuntModel"),
            GffValue::ResRef(self.stunt_model),
        );
        s
    }
}

/// A dialogue node (entry = NPC line, reply = PC choice).
///
/// Entry and reply nodes share the same field layout. The difference is which
/// link list they carry: entry nodes have `RepliesList`, reply nodes have
/// `EntriesList`. The [`Dlg`] struct handles serializing the correct field
/// name based on position.
#[derive(Debug, Clone, PartialEq)]
pub struct DlgNode {
    // --- DialogBase fields ---
    /// Localized display text (`Text`).
    pub text: GffLocalizedString,
    /// Script to run when this node fires (`Script`).
    pub script: ResRef,
    /// Speaker tag override (`Speaker`).
    pub speaker: String,
    /// Wait flags (`WaitFlags`).
    pub wait_flags: u32,
    /// Journal quest tag (`Quest`).
    pub quest: String,
    /// Journal quest entry ID (`QuestEntry`).
    pub quest_entry: u32,
    /// Plot index (`PlotIndex`).
    pub plot_index: i32,
    /// Plot XP percentage (`PlotXPPercentage`).
    pub plot_xp_percentage: f32,
    /// Delay in milliseconds (`Delay`). The sentinel value `0xFFFFFFFF` instructs the engine to read from the root `delay_entry` / `delay_reply` instead and modulate `wait_flags`. With no sound and parent delay 0, the node terminates instantly.
    pub delay: u32,
    /// Fade type (`FadeType`).
    pub fade_type: u8,
    /// Fade color as RGB floats (`FadeColor`). GFF Vector3 type. Discarded if `FadeType` is 0.
    pub fade_color: [f32; 3],
    /// Fade delay in seconds (`FadeDelay`). Discarded if `FadeType` is 0.
    pub fade_delay: f32,
    /// Fade length in seconds (`FadeLength`). Discarded if `FadeType` is 0.
    pub fade_length: f32,
    /// Sound resref (`Sound`). If playback fails, the engine falls back to `vo_resref`.
    pub sound: ResRef,
    /// Voice-over resref (`VO_ResRef`). Played as a fallback when `sound` fails to execute.
    pub vo_resref: ResRef,
    /// Sound-presence bitmask (`SoundExists`).
    ///
    /// A bitmask rather than a flag, which is why it is a byte. An absent one
    /// resolves to [`SOUND_EXISTS_ABSENT`], a value a boolean could not carry,
    /// and the engine forces it to `0` at runtime when both `Sound` and
    /// `VO_ResRef` fail to resolve.
    pub sound_exists: u8,
    /// Per-node animations (`AnimList`).
    pub animations: Vec<DlgAnimation>,

    // --- Camera fields ---
    /// Listener tag override (`Listener`).
    pub listener: String,
    /// Camera angle preset (`CameraAngle`).
    pub camera_angle: u32,
    /// Static camera ID (`CameraID`). Ignored by engine unless `CameraAngle` is 6.
    pub camera_id: i32,
    /// Camera height offset (`CamHeightOffset`).
    pub cam_height_offset: f32,
    /// Target height offset (`TarHeightOffset`).
    pub tar_height_offset: f32,
    /// Camera animation ID (`CameraAnimation`).
    pub camera_animation: u16,
    /// Camera video effect (`CamVidEffect`).
    pub cam_vid_effect: i32,
    /// Camera field of view (`CamFieldOfView`). Aggressively validated; the engine forces this to `-1.0` if the field is missing or explicitly negative.
    pub cam_field_of_view: f32,

    // --- Links to other nodes ---
    /// Links to the next nodes. For entry nodes these point into `ReplyList`;
    /// for reply nodes they point into `EntryList`.
    pub links: Vec<DlgLink>,
}

impl Default for DlgNode {
    fn default() -> Self {
        Self {
            text: GffLocalizedString::new(StrRef::invalid()),
            script: ResRef::blank(),
            speaker: String::new(),
            wait_flags: 0,
            quest: String::new(),
            quest_entry: 0,
            plot_index: -1,
            plot_xp_percentage: 1.0,
            delay: u32::MAX,
            fade_type: 0,
            fade_color: [0.0, 0.0, 0.0],
            fade_delay: 0.0,
            fade_length: 0.0,
            sound: ResRef::blank(),
            vo_resref: ResRef::blank(),
            sound_exists: SOUND_EXISTS_ABSENT,
            animations: Vec::new(),
            listener: String::new(),
            camera_angle: 0,
            camera_id: -1,
            cam_height_offset: 0.0,
            tar_height_offset: 0.0,
            camera_animation: 0,
            cam_vid_effect: -1,
            cam_field_of_view: -1.0,
            links: Vec::new(),
        }
    }
}

impl DlgNode {
    fn from_gff_struct(s: &GffStruct, link_field: &str) -> Self {
        let animations = match s.field("AnimList") {
            Some(GffValue::List(elements)) => {
                elements.iter().map(DlgAnimation::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        let links = match s.field(link_field) {
            Some(GffValue::List(elements)) => {
                elements.iter().map(DlgLink::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        let fade_color = match s.field("FadeColor") {
            Some(GffValue::Vector3(v)) => *v,
            _ => [0.0, 0.0, 0.0],
        };

        Self {
            text: get_locstring(s, "Text")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            script: get_resref(s, "Script").unwrap_or_default(),
            speaker: get_string(s, "Speaker").unwrap_or_default(),
            wait_flags: get_u32(s, "WaitFlags").unwrap_or(0),
            quest: get_string(s, "Quest").unwrap_or_default(),
            quest_entry: get_u32(s, "QuestEntry").unwrap_or(0),
            // Both read a literal 0 when absent. The -1 and 1.0 these used to
            // substitute were plausible-looking sentinels nobody had checked,
            // and neither field is referenced again after its read, so nothing
            // downstream was masking the difference.
            plot_index: get_i32(s, "PlotIndex").unwrap_or(0),
            plot_xp_percentage: get_f32(s, "PlotXPPercentage").unwrap_or(0.0),
            // Reads a literal 0. The 0xFFFFFFFF this used to substitute is the
            // sentinel that redirects a PRESENT Delay to the root
            // DelayEntry/DelayReply, not what an absent one resolves to.
            delay: get_u32(s, "Delay").unwrap_or(0),
            fade_type: get_u8(s, "FadeType").unwrap_or(0),
            fade_color,
            fade_delay: get_f32(s, "FadeDelay").unwrap_or(0.0),
            fade_length: get_f32(s, "FadeLength").unwrap_or(0.0),
            sound: get_resref(s, "Sound").unwrap_or_default(),
            vo_resref: get_resref(s, "VO_ResRef").unwrap_or_default(),
            sound_exists: get_u8(s, "SoundExists").unwrap_or(SOUND_EXISTS_ABSENT),
            animations,
            listener: get_string(s, "Listener").unwrap_or_default(),
            camera_angle: get_u32(s, "CameraAngle").unwrap_or(0),
            // Reads a literal 0. The -1 this used to substitute is what the
            // engine forces downstream when CameraAngle != 6, a post-read
            // correction rather than the read's own default.
            camera_id: get_i32(s, "CameraID").unwrap_or(0),
            cam_height_offset: get_f32(s, "CamHeightOffset").unwrap_or(0.0),
            tar_height_offset: get_f32(s, "TarHeightOffset").unwrap_or(0.0),
            camera_animation: get_u16(s, "CameraAnimation").unwrap_or(0),
            cam_vid_effect: get_i32(s, "CamVidEffect").unwrap_or(-1),
            cam_field_of_view: get_f32(s, "CamFieldOfView").unwrap_or(-1.0),
            links,
        }
    }

    fn to_gff_struct(
        &self,
        link_field: GffLabel,
        include_display_inactive: bool,
        struct_id: i32,
    ) -> GffStruct {
        let mut s = GffStruct::new(struct_id);

        upsert_field(
            &mut s,
            gff_label!("Text"),
            GffValue::LocalizedString(self.text.clone()),
        );
        upsert_field(&mut s, gff_label!("Script"), GffValue::ResRef(self.script));
        upsert_field(
            &mut s,
            gff_label!("Speaker"),
            GffValue::String(self.speaker.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("WaitFlags"),
            GffValue::UInt32(self.wait_flags),
        );
        upsert_field(
            &mut s,
            gff_label!("Quest"),
            GffValue::String(self.quest.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("QuestEntry"),
            GffValue::UInt32(self.quest_entry),
        );
        upsert_field(
            &mut s,
            gff_label!("PlotIndex"),
            GffValue::Int32(self.plot_index),
        );
        upsert_field(
            &mut s,
            gff_label!("PlotXPPercentage"),
            GffValue::Single(self.plot_xp_percentage),
        );
        upsert_field(&mut s, gff_label!("Delay"), GffValue::UInt32(self.delay));
        upsert_field(
            &mut s,
            gff_label!("FadeType"),
            GffValue::UInt8(self.fade_type),
        );
        upsert_field(
            &mut s,
            gff_label!("FadeColor"),
            GffValue::Vector3(self.fade_color),
        );
        upsert_field(
            &mut s,
            gff_label!("FadeDelay"),
            GffValue::Single(self.fade_delay),
        );
        upsert_field(
            &mut s,
            gff_label!("FadeLength"),
            GffValue::Single(self.fade_length),
        );
        upsert_field(&mut s, gff_label!("Sound"), GffValue::ResRef(self.sound));
        upsert_field(
            &mut s,
            gff_label!("VO_ResRef"),
            GffValue::ResRef(self.vo_resref),
        );
        upsert_field(
            &mut s,
            gff_label!("SoundExists"),
            GffValue::UInt8(self.sound_exists),
        );

        let anim_structs: Vec<GffStruct> =
            self.animations.iter().map(|a| a.to_gff_struct()).collect();
        upsert_field(&mut s, gff_label!("AnimList"), GffValue::List(anim_structs));

        upsert_field(
            &mut s,
            gff_label!("Listener"),
            GffValue::String(self.listener.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("CameraAngle"),
            GffValue::UInt32(self.camera_angle),
        );
        upsert_field(
            &mut s,
            gff_label!("CameraID"),
            GffValue::Int32(self.camera_id),
        );
        upsert_field(
            &mut s,
            gff_label!("CamHeightOffset"),
            GffValue::Single(self.cam_height_offset),
        );
        upsert_field(
            &mut s,
            gff_label!("TarHeightOffset"),
            GffValue::Single(self.tar_height_offset),
        );
        upsert_field(
            &mut s,
            gff_label!("CameraAnimation"),
            GffValue::UInt16(self.camera_animation),
        );
        upsert_field(
            &mut s,
            gff_label!("CamVidEffect"),
            GffValue::Int32(self.cam_vid_effect),
        );
        upsert_field(
            &mut s,
            gff_label!("CamFieldOfView"),
            GffValue::Single(self.cam_field_of_view),
        );

        let link_structs: Vec<GffStruct> = self
            .links
            .iter()
            .map(|l| l.to_gff_struct(include_display_inactive))
            .collect();
        upsert_field(&mut s, link_field, GffValue::List(link_structs));

        s
    }
}

/// What `SoundExists` resolves to when a node does not carry it.
///
/// A genuine oddity: not `0`, not `1`. Nothing overrides it except an explicit
/// file value or the runtime downgrade that forces `0` when both `Sound` and
/// `VO_ResRef` fail to resolve, so a reader substituting `0` reports the
/// downgraded state for every node that merely omitted the field.
pub const SOUND_EXISTS_ABSENT: u8 = 0x80;

/// Typed DLG model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Dlg {
    // --- Conversation config ---
    /// Camera model resref (`CameraModel`).
    pub camera_model: ResRef,
    /// Delay before entry lines in ms (`DelayEntry`). If missing, safely defaults to 0.
    pub delay_entry: u32,
    /// Delay before reply lines in ms (`DelayReply`). If missing, safely defaults to 0.
    pub delay_reply: u32,
    /// End-conversation script (`EndConversation`). Fallback to empty string `""` if missing.
    pub end_conversation: ResRef,
    /// End-conversation-abort script (`EndConverAbort`). Fallback to empty string `""` if missing.
    pub end_conver_abort: ResRef,
    /// Skippable flag (`Skippable`). Explicitly defaults to `1` (True) if missing.
    pub skippable: bool,
    /// Conversation type (`ConversationType`). `0` = Cinematic, `1` = Computer, `2` = Special. The Cinematic variant explicitly unstealths the entire party at runtime.
    pub conversation_type: i32,
    /// Computer type (`ComputerType`). Ignored by engine unless `ConversationType` is 1.
    pub computer_type: u8,
    /// Ambient music track (`AmbientTrack`). Fallback to empty string `""` if missing.
    pub ambient_track: ResRef,
    /// Unequip-items flag (`UnequipItems`).
    pub unequip_items: bool,
    /// Unequip-head-item flag (`UnequipHItem`).
    pub unequip_h_item: bool,
    /// Animated-cutscene flag (`AnimatedCut`). When non-zero, the engine forces a global unpauseable state for the duration of the conversation.
    pub animated_cut: bool,
    /// Old-hit-check flag (`OldHitCheck`).
    pub old_hit_check: bool,

    // --- Node arrays ---
    /// Starting links (point into `entries` by index).
    pub starting_list: Vec<DlgLink>,
    /// Entry nodes (NPC dialogue lines).
    pub entries: Vec<DlgNode>,
    /// Reply nodes (PC dialogue choices).
    pub replies: Vec<DlgNode>,
    /// Cutscene stunt actors.
    pub stunt_list: Vec<DlgStunt>,
}

impl Default for Dlg {
    fn default() -> Self {
        Self {
            camera_model: ResRef::blank(),
            delay_entry: 0,
            delay_reply: 0,
            end_conversation: ResRef::blank(),
            end_conver_abort: ResRef::blank(),
            skippable: true,
            conversation_type: 0,
            computer_type: 0,
            ambient_track: ResRef::blank(),
            unequip_items: false,
            unequip_h_item: false,
            animated_cut: false,
            old_hit_check: false,
            starting_list: Vec::new(),
            entries: Vec::new(),
            replies: Vec::new(),
            stunt_list: Vec::new(),
        }
    }
}

impl Dlg {
    /// Creates an empty DLG value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed DLG data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, DlgError> {
        if gff.file_type != *b"DLG " && gff.file_type != *b"GFF " {
            return Err(DlgError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let starting_list = match root.field("StartingList") {
            Some(GffValue::List(elements)) => {
                elements.iter().map(DlgLink::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        let entries = match root.field("EntryList") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(|s| DlgNode::from_gff_struct(s, "RepliesList"))
                .collect(),
            _ => Vec::new(),
        };

        let replies = match root.field("ReplyList") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(|s| DlgNode::from_gff_struct(s, "EntriesList"))
                .collect(),
            _ => Vec::new(),
        };

        let stunt_list = match root.field("StuntList") {
            Some(GffValue::List(elements)) => {
                elements.iter().map(DlgStunt::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        Ok(Self {
            camera_model: get_resref(root, "CameraModel").unwrap_or_default(),
            delay_entry: get_u32(root, "DelayEntry").unwrap_or(0),
            delay_reply: get_u32(root, "DelayReply").unwrap_or(0),
            end_conversation: get_resref(root, "EndConversation").unwrap_or_default(),
            end_conver_abort: get_resref(root, "EndConverAbort").unwrap_or_default(),
            skippable: get_bool(root, "Skippable").unwrap_or(true),
            conversation_type: get_i32(root, "ConversationType").unwrap_or(0),
            computer_type: get_u8(root, "ComputerType").unwrap_or(0),
            ambient_track: get_resref(root, "AmbientTrack").unwrap_or_default(),
            unequip_items: get_bool(root, "UnequipItems").unwrap_or(false),
            unequip_h_item: get_bool(root, "UnequipHItem").unwrap_or(false),
            animated_cut: get_bool(root, "AnimatedCut").unwrap_or(false),
            old_hit_check: get_bool(root, "OldHitCheck").unwrap_or(false),
            starting_list,
            entries,
            replies,
            stunt_list,
        })
    }

    /// Converts this typed DLG value into a GFF container.
    ///
    /// All modeled fields are written explicitly from the typed representation.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(
            &mut root,
            gff_label!("CameraModel"),
            GffValue::ResRef(self.camera_model),
        );
        upsert_field(
            &mut root,
            gff_label!("DelayEntry"),
            GffValue::UInt32(self.delay_entry),
        );
        upsert_field(
            &mut root,
            gff_label!("DelayReply"),
            GffValue::UInt32(self.delay_reply),
        );
        upsert_field(
            &mut root,
            gff_label!("EndConversation"),
            GffValue::ResRef(self.end_conversation),
        );
        upsert_field(
            &mut root,
            gff_label!("EndConverAbort"),
            GffValue::ResRef(self.end_conver_abort),
        );
        upsert_field(
            &mut root,
            gff_label!("Skippable"),
            GffValue::UInt8(u8::from(self.skippable)),
        );
        upsert_field(
            &mut root,
            gff_label!("ConversationType"),
            GffValue::Int32(self.conversation_type),
        );
        upsert_field(
            &mut root,
            gff_label!("ComputerType"),
            GffValue::UInt8(self.computer_type),
        );
        upsert_field(
            &mut root,
            gff_label!("AmbientTrack"),
            GffValue::ResRef(self.ambient_track),
        );
        upsert_field(
            &mut root,
            gff_label!("UnequipItems"),
            GffValue::UInt8(u8::from(self.unequip_items)),
        );
        upsert_field(
            &mut root,
            gff_label!("UnequipHItem"),
            GffValue::UInt8(u8::from(self.unequip_h_item)),
        );
        upsert_field(
            &mut root,
            gff_label!("AnimatedCut"),
            GffValue::UInt8(u8::from(self.animated_cut)),
        );
        upsert_field(
            &mut root,
            gff_label!("OldHitCheck"),
            GffValue::UInt8(u8::from(self.old_hit_check)),
        );

        // Starting list (reply->entry link schema, no DisplayInactive).
        let start_structs: Vec<GffStruct> = self
            .starting_list
            .iter()
            .map(|l| l.to_gff_struct(false))
            .collect();
        upsert_field(
            &mut root,
            gff_label!("StartingList"),
            GffValue::List(start_structs),
        );

        // Entry nodes (struct_id=0, links go to RepliesList with DisplayInactive).
        let entry_structs: Vec<GffStruct> = self
            .entries
            .iter()
            .map(|n| n.to_gff_struct(gff_label!("RepliesList"), true, 0))
            .collect();
        upsert_field(
            &mut root,
            gff_label!("EntryList"),
            GffValue::List(entry_structs),
        );

        // Reply nodes (struct_id=1, links go to EntriesList without DisplayInactive).
        let reply_structs: Vec<GffStruct> = self
            .replies
            .iter()
            .map(|n| n.to_gff_struct(gff_label!("EntriesList"), false, 1))
            .collect();
        upsert_field(
            &mut root,
            gff_label!("ReplyList"),
            GffValue::List(reply_structs),
        );

        // Stunt list.
        let stunt_structs: Vec<GffStruct> = self
            .stunt_list
            .iter()
            .map(|st| st.to_gff_struct())
            .collect();
        upsert_field(
            &mut root,
            gff_label!("StuntList"),
            GffValue::List(stunt_structs),
        );

        Gff::new(*b"DLG ", root)
    }
}

/// Errors produced while reading or writing typed DLG data.
#[derive(Debug, Error)]
pub enum DlgError {
    /// Source file type is not supported by this parser.
    #[error("unsupported DLG file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed DLG data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_dlg<R: Read>(reader: &mut R) -> Result<Dlg, DlgError> {
    let gff = read_gff(reader)?;
    Dlg::from_gff(&gff)
}

/// Reads typed DLG data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_dlg_from_bytes(bytes: &[u8]) -> Result<Dlg, DlgError> {
    let gff = read_gff_from_bytes(bytes)?;
    Dlg::from_gff(&gff)
}

/// Writes typed DLG data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, dlg))
)]
pub fn write_dlg<W: Write>(writer: &mut W, dlg: &Dlg) -> Result<(), DlgError> {
    let gff = dlg.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed DLG data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(dlg)))]
pub fn write_dlg_to_vec(dlg: &Dlg) -> Result<Vec<u8>, DlgError> {
    let mut cursor = Cursor::new(Vec::new());
    write_dlg(&mut cursor, dlg)?;
    Ok(cursor.into_inner())
}

// =========================================================================
// Leaf sub-schemas (no nested children)
// =========================================================================

/// Entry->Reply link children (`RepliesList` entries within each EntryList node).
static ENTRY_REPLY_LINK_CHILDREN: &[FieldSchema] = &[
    // Dead: the label strings do not exist in the compiled engine, so no
    // read path can name them. See dlg.md's "Fields the Loader Never Reads".
    FieldSchema {
        label: "IsChild",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "the label string does not exist anywhere in the engine binary, so no read path can name it",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkComment",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "the label string does not exist anywhere in the engine binary, so no read path can name it",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Active",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an absent Active is an empty resref and genuinely means always active, since the condition check returns true for an empty resref without running a script")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Index",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an absent Index resolves to 0 and is bounds-checked like an explicit 0, so it silently links to the first element of the target list")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DisplayInactive",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: DisplayInactive defaults to 0, which drops a failing reply from the outgoing list rather than showing it disabled")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// Reply->Entry link children (`EntriesList` entries within each ReplyList node).
///
/// Also used by `StartingList` entries (same schema: Active + Index).
static REPLY_ENTRY_LINK_CHILDREN: &[FieldSchema] = &[
    // Dead: the label strings do not exist in the compiled engine, so no
    // read path can name them. See dlg.md's "Fields the Loader Never Reads".
    FieldSchema {
        label: "IsChild",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "the label string does not exist anywhere in the engine binary, so no read path can name it",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkComment",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "the label string does not exist anywhere in the engine binary, so no read path can name it",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Active",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an absent Active is an empty resref and genuinely means always active, since the condition check returns true for an empty resref without running a script")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Index",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an absent Index resolves to 0 and is bounds-checked like an explicit 0, so it silently links to the first element of the target list")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// AnimList entry children (per-node animation list).
static ANIM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Participant",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Animation",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// StuntList entry children (cutscene actor models).
static STUNT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Participant",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "StuntModel",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

// =========================================================================
// Node sub-schemas (reference leaf schemas)
// =========================================================================

/// Entry node children: LoadDialogBase + LoadDialogCamera + RepliesList link.
static ENTRY_NODE_CHILDREN: &[FieldSchema] = &[
    // Dead: the label strings do not exist in the compiled engine, so no
    // read path can name them. See dlg.md's "Fields the Loader Never Reads".
    FieldSchema {
        label: "Comment",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "the label string does not exist anywhere in the engine binary, so no read path can name it",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    // --- LoadDialogBase fields ---
    FieldSchema {
        label: "Text",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Script",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Speaker",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "WaitFlags",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Quest",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "QuestEntry",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PlotIndex",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PlotXPPercentage",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Delay",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeColor",
        expected_type: GffType::Vector3,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Vector3([0.0, 0.0, 0.0]), DocCitation::new("dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeDelay",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeLength",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Sound",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "VO_ResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: each read constructs its own fresh empty resref immediately before the call, not a value carried over from Sound or from any prior state")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SoundExists",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(128), DocCitation::new("dlg.md: SoundExists resolves to 0x80 when absent, not 0 or 1, and neither the runtime downgrade nor an explicit file value overrides that")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AnimList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(ANIM_LIST_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    // --- LoadDialogCamera fields ---
    FieldSchema {
        label: "Listener",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CameraAngle",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: CameraAngle defaults to 0, a plain ungated default; it is the value later checked against 6 to gate CameraID, but the default carries no special meaning")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CamHeightOffset",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TarHeightOffset",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CameraAnimation",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt16(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CamVidEffect",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(-1), DocCitation::new("dlg.md: CamVidEffect defaults to -1 if missing, confirmed against the binary")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CamFieldOfView",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(-1.0), DocCitation::new("dlg.md: an entirely missing CamFieldOfView forces the perspective to -1.0, the same value an explicitly negative one produces")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    // --- Entry-specific link list ---
    FieldSchema {
        label: "RepliesList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(ENTRY_REPLY_LINK_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
];

/// Reply node children: LoadDialogBase + LoadDialogCamera + EntriesList link.
static REPLY_NODE_CHILDREN: &[FieldSchema] = &[
    // Dead: the label strings do not exist in the compiled engine, so no
    // read path can name them. See dlg.md's "Fields the Loader Never Reads".
    FieldSchema {
        label: "Comment",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "the label string does not exist anywhere in the engine binary, so no read path can name it",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    // --- LoadDialogBase fields (identical to entry) ---
    FieldSchema {
        label: "Text",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Script",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Speaker",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "WaitFlags",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Quest",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "QuestEntry",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PlotIndex",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PlotXPPercentage",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Delay",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeColor",
        expected_type: GffType::Vector3,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Vector3([0.0, 0.0, 0.0]), DocCitation::new("dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeDelay",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FadeLength",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Sound",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "VO_ResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: each read constructs its own fresh empty resref immediately before the call, not a value carried over from Sound or from any prior state")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SoundExists",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(128), DocCitation::new("dlg.md: SoundExists resolves to 0x80 when absent, not 0 or 1, and neither the runtime downgrade nor an explicit file value overrides that")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AnimList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(ANIM_LIST_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    // --- LoadDialogCamera fields (identical to entry) ---
    FieldSchema {
        label: "Listener",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CameraAngle",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: CameraAngle defaults to 0, a plain ungated default; it is the value later checked against 6 to gate CameraID, but the default carries no special meaning")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CamHeightOffset",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TarHeightOffset",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CameraAnimation",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt16(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CamVidEffect",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(-1), DocCitation::new("dlg.md: CamVidEffect defaults to -1 if missing, confirmed against the binary")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CamFieldOfView",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(-1.0), DocCitation::new("dlg.md: an entirely missing CamFieldOfView forces the perspective to -1.0, the same value an explicitly negative one produces")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    // --- Reply-specific link list ---
    FieldSchema {
        label: "EntriesList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(REPLY_ENTRY_LINK_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Dlg {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // Dead: the label strings do not exist in the compiled engine, so no
            // read path can name them. See dlg.md's "Fields the Loader Never Reads".
            FieldSchema {
                label: "NumWords",
                expected_type: GffType::UInt32,
                life: FieldLife::ReadOnlyDead(
                    "the label string does not exist anywhere in the engine binary, so no read path can name it",
                ),
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "VO_ID",
                expected_type: GffType::String,
                life: FieldLife::ReadOnlyDead(
                    "the label string does not exist anywhere in the engine binary, so no read path can name it",
                ),
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Conversation config (13 scalars) ---
            FieldSchema {
                label: "CameraModel",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DelayEntry",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DelayReply",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "EndConversation",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "EndConverAbort",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Skippable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(1), DocCitation::new("dlg.md: Skippable explicitly defaults to 1 (true) when missing")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ConversationType",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("dlg.md: ConversationType defaults to 0 and that default is itself the sentinel deciding the branch, so an absent field takes the Cinematic path")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ComputerType",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AmbientTrack",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "UnequipItems",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "UnequipHItem",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AnimatedCut",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OldHitCheck",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("dlg.md: an unconditional literal default at the read site")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Lists (4) ---
            FieldSchema {
                label: "EntryList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(ENTRY_NODE_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ReplyList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(REPLY_NODE_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "StartingList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(REPLY_ENTRY_LINK_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "StuntList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(STUNT_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_inactive_is_omitted_at_its_default_and_written_otherwise() {
        // Both directions, and each failure is different. Vanilla never
        // writes this field, so writing a zero would put one on every link
        // the engine leaves out. Writing it when set is the other half: an
        // omitted field reads back as the constant, which would drop the
        // flag silently.
        let cleared = DlgLink::default();
        assert!(!cleared.display_inactive);
        assert!(cleared
            .to_gff_struct(true)
            .field("DisplayInactive")
            .is_none());

        let set = DlgLink {
            display_inactive: true,
            ..DlgLink::default()
        };
        let written = set.to_gff_struct(true);
        assert_eq!(written.field("DisplayInactive"), Some(&GffValue::UInt8(1)));
        assert!(DlgLink::from_gff_struct(&written).display_inactive);
    }

    /// Build a minimal DLG GFF for testing.
    fn make_test_dlg_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("CameraModel"), GffValue::resref_lit(""));
        root.push_field(gff_label!("DelayEntry"), GffValue::UInt32(0));
        root.push_field(gff_label!("DelayReply"), GffValue::UInt32(0));
        root.push_field(
            gff_label!("EndConversation"),
            GffValue::resref_lit("k_end_conv"),
        );
        root.push_field(
            gff_label!("EndConverAbort"),
            GffValue::resref_lit("k_end_abort"),
        );
        root.push_field(gff_label!("Skippable"), GffValue::UInt8(1));
        root.push_field(gff_label!("ConversationType"), GffValue::Int32(0));
        root.push_field(gff_label!("ComputerType"), GffValue::UInt8(0));
        root.push_field(gff_label!("AmbientTrack"), GffValue::resref_lit(""));
        root.push_field(gff_label!("UnequipItems"), GffValue::UInt8(0));
        root.push_field(gff_label!("UnequipHItem"), GffValue::UInt8(0));
        root.push_field(gff_label!("AnimatedCut"), GffValue::UInt8(1));
        root.push_field(gff_label!("OldHitCheck"), GffValue::UInt8(0));

        // Starting list: one link pointing to entry 0.
        let mut start_link = GffStruct::new(0);
        start_link.push_field(gff_label!("Active"), GffValue::resref_lit("k_cond_start"));
        start_link.push_field(gff_label!("Index"), GffValue::UInt32(0));
        root.push_field(gff_label!("StartingList"), GffValue::List(vec![start_link]));

        // Entry 0: NPC says "Hello", links to reply 0.
        let mut entry0 = GffStruct::new(0);
        entry0.push_field(
            gff_label!("Text"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(50000))),
        );
        entry0.push_field(gff_label!("Script"), GffValue::resref_lit("k_entry_fire"));
        entry0.push_field(gff_label!("Speaker"), GffValue::String("Bastila".into()));
        entry0.push_field(gff_label!("WaitFlags"), GffValue::UInt32(0));
        entry0.push_field(gff_label!("Quest"), GffValue::String("".into()));
        entry0.push_field(gff_label!("QuestEntry"), GffValue::UInt32(0));
        entry0.push_field(gff_label!("PlotIndex"), GffValue::Int32(-1));
        entry0.push_field(gff_label!("PlotXPPercentage"), GffValue::Single(1.0));
        entry0.push_field(gff_label!("Delay"), GffValue::UInt32(u32::MAX));
        entry0.push_field(gff_label!("FadeType"), GffValue::UInt8(0));
        entry0.push_field(gff_label!("FadeColor"), GffValue::Vector3([0.0, 0.0, 0.0]));
        entry0.push_field(gff_label!("FadeDelay"), GffValue::Single(0.0));
        entry0.push_field(gff_label!("FadeLength"), GffValue::Single(0.0));
        entry0.push_field(gff_label!("Sound"), GffValue::resref_lit(""));
        entry0.push_field(
            gff_label!("VO_ResRef"),
            GffValue::resref_lit("n_bastila_hi"),
        );
        entry0.push_field(gff_label!("SoundExists"), GffValue::UInt8(1));
        entry0.push_field(gff_label!("Listener"), GffValue::String("".into()));
        entry0.push_field(gff_label!("CameraAngle"), GffValue::UInt32(4));
        entry0.push_field(gff_label!("CameraID"), GffValue::Int32(-1));
        entry0.push_field(gff_label!("CamHeightOffset"), GffValue::Single(0.0));
        entry0.push_field(gff_label!("TarHeightOffset"), GffValue::Single(0.0));
        entry0.push_field(gff_label!("CameraAnimation"), GffValue::UInt16(0));
        entry0.push_field(gff_label!("CamVidEffect"), GffValue::Int32(-1));
        entry0.push_field(gff_label!("CamFieldOfView"), GffValue::Single(-1.0));

        // Anim list on entry 0.
        let mut anim = GffStruct::new(0);
        anim.push_field(
            gff_label!("Participant"),
            GffValue::String("Bastila".into()),
        );
        anim.push_field(gff_label!("Animation"), GffValue::UInt16(28));
        entry0.push_field(gff_label!("AnimList"), GffValue::List(vec![anim]));

        // Entry 0 links to reply 0 with DisplayInactive.
        let mut reply_link = GffStruct::new(0);
        reply_link.push_field(gff_label!("Active"), GffValue::resref_lit(""));
        reply_link.push_field(gff_label!("Index"), GffValue::UInt32(0));
        reply_link.push_field(gff_label!("DisplayInactive"), GffValue::UInt8(1));
        entry0.push_field(gff_label!("RepliesList"), GffValue::List(vec![reply_link]));

        // Reply 0: PC says "Goodbye", links back to entry 0.
        let mut reply0 = GffStruct::new(1);
        reply0.push_field(
            gff_label!("Text"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(50001))),
        );
        reply0.push_field(gff_label!("Script"), GffValue::resref_lit("k_reply_fire"));
        reply0.push_field(gff_label!("Speaker"), GffValue::String("".into()));
        reply0.push_field(gff_label!("WaitFlags"), GffValue::UInt32(0));
        reply0.push_field(gff_label!("Quest"), GffValue::String("".into()));
        reply0.push_field(gff_label!("QuestEntry"), GffValue::UInt32(0));
        reply0.push_field(gff_label!("PlotIndex"), GffValue::Int32(-1));
        reply0.push_field(gff_label!("PlotXPPercentage"), GffValue::Single(1.0));
        reply0.push_field(gff_label!("Delay"), GffValue::UInt32(u32::MAX));
        reply0.push_field(gff_label!("FadeType"), GffValue::UInt8(0));
        reply0.push_field(gff_label!("FadeColor"), GffValue::Vector3([0.0, 0.0, 0.0]));
        reply0.push_field(gff_label!("FadeDelay"), GffValue::Single(0.0));
        reply0.push_field(gff_label!("FadeLength"), GffValue::Single(0.0));
        reply0.push_field(gff_label!("Sound"), GffValue::resref_lit(""));
        reply0.push_field(gff_label!("VO_ResRef"), GffValue::resref_lit(""));
        reply0.push_field(gff_label!("SoundExists"), GffValue::UInt8(0));
        reply0.push_field(gff_label!("AnimList"), GffValue::List(vec![]));
        reply0.push_field(gff_label!("Listener"), GffValue::String("".into()));
        reply0.push_field(gff_label!("CameraAngle"), GffValue::UInt32(0));
        reply0.push_field(gff_label!("CameraID"), GffValue::Int32(-1));
        reply0.push_field(gff_label!("CamHeightOffset"), GffValue::Single(0.0));
        reply0.push_field(gff_label!("TarHeightOffset"), GffValue::Single(0.0));
        reply0.push_field(gff_label!("CameraAnimation"), GffValue::UInt16(0));
        reply0.push_field(gff_label!("CamVidEffect"), GffValue::Int32(-1));
        reply0.push_field(gff_label!("CamFieldOfView"), GffValue::Single(-1.0));

        let mut entry_link = GffStruct::new(0);
        entry_link.push_field(gff_label!("Active"), GffValue::resref_lit(""));
        entry_link.push_field(gff_label!("Index"), GffValue::UInt32(0));
        reply0.push_field(gff_label!("EntriesList"), GffValue::List(vec![entry_link]));

        root.push_field(gff_label!("EntryList"), GffValue::List(vec![entry0]));
        root.push_field(gff_label!("ReplyList"), GffValue::List(vec![reply0]));

        // Stunt list with one actor.
        let mut stunt = GffStruct::new(0);
        stunt.push_field(
            gff_label!("Participant"),
            GffValue::String("Bastila".into()),
        );
        stunt.push_field(
            gff_label!("StuntModel"),
            GffValue::resref_lit("p_bastilabb"),
        );
        root.push_field(gff_label!("StuntList"), GffValue::List(vec![stunt]));

        Gff::new(*b"DLG ", root)
    }

    #[test]
    fn reads_conversation_config() {
        let gff = make_test_dlg_gff();
        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");

        assert_eq!(dlg.end_conversation, "k_end_conv");
        assert_eq!(dlg.end_conver_abort, "k_end_abort");
        assert!(dlg.skippable);
        assert_eq!(dlg.conversation_type, 0);
        assert!(dlg.animated_cut);
        assert!(!dlg.old_hit_check);
    }

    #[test]
    fn reads_starting_list() {
        let gff = make_test_dlg_gff();
        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");

        assert_eq!(dlg.starting_list.len(), 1);
        assert_eq!(dlg.starting_list[0].active, "k_cond_start");
        assert_eq!(dlg.starting_list[0].index, 0);
    }

    #[test]
    fn reads_entry_node() {
        let gff = make_test_dlg_gff();
        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");

        assert_eq!(dlg.entries.len(), 1);
        let entry = &dlg.entries[0];
        assert_eq!(entry.text.string_ref.raw(), 50000);
        assert_eq!(entry.script, "k_entry_fire");
        assert_eq!(entry.speaker, "Bastila");
        assert_eq!(entry.vo_resref, "n_bastila_hi");
        assert_eq!(entry.sound_exists, 1);
        assert_eq!(entry.camera_angle, 4);
        assert_eq!(entry.animations.len(), 1);
        assert_eq!(entry.animations[0].participant, "Bastila");
        assert_eq!(entry.animations[0].animation, 28);
        assert_eq!(entry.links.len(), 1);
        assert_eq!(entry.links[0].index, 0);
        assert!(entry.links[0].display_inactive);
    }

    #[test]
    fn reads_reply_node() {
        let gff = make_test_dlg_gff();
        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");

        assert_eq!(dlg.replies.len(), 1);
        let reply = &dlg.replies[0];
        assert_eq!(reply.text.string_ref.raw(), 50001);
        assert_eq!(reply.script, "k_reply_fire");
        assert_eq!(reply.sound_exists, 0);
        assert_eq!(reply.links.len(), 1);
        assert_eq!(reply.links[0].index, 0);
    }

    #[test]
    fn reads_stunt_list() {
        let gff = make_test_dlg_gff();
        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");

        assert_eq!(dlg.stunt_list.len(), 1);
        assert_eq!(dlg.stunt_list[0].participant, "Bastila");
        assert_eq!(dlg.stunt_list[0].stunt_model, "p_bastilabb");
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let gff = make_test_dlg_gff();
        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");
        let bytes = write_dlg_to_vec(&dlg).expect("write succeeds");
        let reparsed = read_dlg_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(dlg, reparsed);
    }

    #[test]
    fn fade_color_roundtrips_as_vector3() {
        let mut gff = make_test_dlg_gff();
        // Set a non-default FadeColor on entry 0.
        if let Some(GffValue::List(ref mut entries)) = gff
            .root
            .fields
            .iter_mut()
            .find(|f| f.label == "EntryList")
            .map(|f| &mut f.value)
        {
            // Replace the default [0,0,0] with a visible red.
            if let Some(field) = entries[0]
                .fields
                .iter_mut()
                .find(|f| f.label == "FadeColor")
            {
                field.value = GffValue::Vector3([1.0, 0.0, 0.0]);
            }
        }

        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");
        assert_eq!(dlg.entries[0].fade_color, [1.0, 0.0, 0.0]);

        let bytes = write_dlg_to_vec(&dlg).expect("write succeeds");
        let reparsed = read_dlg_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(reparsed.entries[0].fade_color, [1.0, 0.0, 0.0]);

        // Verify the GFF value is Vector3, not Struct.
        let rebuilt = dlg.to_gff();
        if let Some(GffValue::List(entries)) = rebuilt.root.field("EntryList") {
            let fade = entries[0]
                .field("FadeColor")
                .expect("FadeColor must be present");
            assert!(
                matches!(fade, GffValue::Vector3([1.0, 0.0, 0.0])),
                "FadeColor must be GffValue::Vector3, got {fade:?}"
            );
        } else {
            panic!("EntryList missing from rebuilt GFF");
        }
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let gff = make_test_dlg_gff();
        let mut dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");
        dlg.end_conversation = ResRef::new("k_end_new").expect("valid test resref");
        dlg.entries[0].speaker = "Carth".into();
        dlg.entries[0].links[0].display_inactive = false;

        let bytes = write_dlg_to_vec(&dlg).expect("write succeeds");
        let reparsed = read_dlg_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.end_conversation, "k_end_new");
        assert_eq!(reparsed.entries[0].speaker, "Carth");
        assert!(!reparsed.entries[0].links[0].display_inactive);
    }

    #[test]
    fn read_dlg_from_reader_matches_bytes_path() {
        let gff = make_test_dlg_gff();
        let bytes = {
            let mut c = Cursor::new(Vec::new());
            write_gff(&mut c, &gff).expect("test GFF serializes cleanly");
            c.into_inner()
        };

        let mut cursor = Cursor::new(&bytes);
        let via_reader = read_dlg(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_dlg_from_bytes(&bytes).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_dlg_file_type() {
        let mut gff = make_test_dlg_gff();
        gff.file_type = *b"UTT ";

        let err = Dlg::from_gff(&gff).expect_err("UTT must be rejected as DLG input");
        assert!(matches!(
            err,
            DlgError::UnsupportedFileType(file_type) if file_type == *b"UTT "
        ));
    }

    #[test]
    fn write_dlg_matches_direct_gff_writer() {
        let gff = make_test_dlg_gff();
        let dlg = Dlg::from_gff(&gff).expect("test GFF is well-formed");

        let via_typed = write_dlg_to_vec(&dlg).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &dlg.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Dlg::schema().len(), 19);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Dlg::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in DLG schema");
    }

    #[test]
    fn schema_entry_node_count() {
        let entry_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "EntryList")
            .expect("EntryList must exist");
        let children = entry_list.children.expect("EntryList must have children");
        assert_eq!(children.len(), 27);
    }

    #[test]
    fn schema_reply_node_count() {
        let reply_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "ReplyList")
            .expect("ReplyList must exist");
        let children = reply_list.children.expect("ReplyList must have children");
        assert_eq!(children.len(), 27);
    }
}
