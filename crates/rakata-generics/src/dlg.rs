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

use rakata_core::ResRef;
use rakata_formats::gff::{upsert_field, GffLabel};
use rakata_formats::gff_label;
use rakata_formats::schema::FromGff;
use rakata_formats::schema::GffScalar;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct, GffValue,
};
use thiserror::Error;

/// What a `RepliesList` element carries beyond a link's own four labels.
///
/// Declared apart from [`DlgLink`] because the same element type serves three
/// lists and only this one holds the flag. A link type declaring it outright
/// would put the label in `EntriesList` and `StartingList` too, where no file
/// carries it.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(DisplayInactive, wire = u8, stamped)]
pub struct DlgLinkDisplayInactive {}

/// What an `EntryList` element carries beyond a node's own twenty-six.
///
/// An entry node's links live under `RepliesList` and a reply node's under
/// `EntriesList`. One label apiece, and the twenty-six they share stay
/// twenty-six declarations reached twice rather than fifty-two.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(
    RepliesList,
    list = DlgLink,
    element_extra = DlgLinkDisplayInactive,
    element_id = positional,
    unexamined
)]
pub struct DlgNodeRepliesTail {}

/// What a `ReplyList` element carries beyond a node's own twenty-six.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(EntriesList, list = DlgLink, element_id = positional, unexamined)]
pub struct DlgNodeEntriesTail {}

/// A link between dialogue nodes (condition + target index).
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(IsChild, wire = u8, read_only_dead = "the label string does not exist anywhere in the engine binary, so no read path can name it", unexamined)]
#[gff_entry(LinkComment, wire = String, read_only_dead = "the label string does not exist anywhere in the engine binary, so no read path can name it", unexamined)]
pub struct DlgLink {
    /// Condition script (`Active`). Empty resref means always active.
    #[gff(Active, stamped)]
    pub active: ResRef,
    /// Target node index (`Index`) in the corresponding node array. Exceeding bounds causes fatal engine load failure.
    #[gff(Index, stamped)]
    pub index: u32,
    /// Display-inactive flag (`DisplayInactive`), declared on
    /// [`DlgLinkDisplayInactive`] because only a `RepliesList` element carries
    /// it. Only meaningful on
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
    /// Reads one link element.
    ///
    /// Named apart from the generated pair because it is not the same
    /// signature: which list a link sits in decides one of its labels, so the
    /// caller has to say.
    ///
    /// The flag is declared on [`DlgLinkDisplayInactive`] rather than here,
    /// so the derive supplies neither half and both live on this type.
    fn read_link(structure: &GffStruct) -> Self {
        Self {
            display_inactive: structure
                .field("DisplayInactive")
                .and_then(<bool as GffScalar>::from_gff_value)
                .unwrap_or(false),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one link element, with the flag only where its list carries it.
    ///
    /// Omitted because no vanilla dialogue and no save carries the label, not
    /// because its value equals a constant. Those coincide here and are
    /// different rules: the second would also drop the label out of a file
    /// that set it explicitly at its default.
    fn write_link(&self, structure: &mut GffStruct, carries_display_inactive: bool) {
        self.write_declared(structure);
        if carries_display_inactive && self.display_inactive {
            upsert_field(
                structure,
                gff_label!("DisplayInactive"),
                GffValue::UInt8(u8::from(self.display_inactive)),
            );
        }
    }
}

/// A per-node animation entry.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct DlgAnimation {
    /// Participant tag (`Participant`).
    #[gff(Participant, unexamined)]
    pub participant: String,
    /// Animation ID (`Animation`).
    #[gff(Animation, unexamined)]
    pub animation: u16,
}

/// A cutscene stunt actor entry.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct DlgStunt {
    /// Participant tag (`Participant`).
    #[gff(Participant, unexamined)]
    pub participant: String,
    /// Stunt model resref (`StuntModel`).
    #[gff(StuntModel, unexamined)]
    pub stunt_model: ResRef,
}

/// A dialogue node (entry = NPC line, reply = PC choice).
///
/// Entry and reply nodes share the same field layout. The difference is which
/// link list they carry: entry nodes have `RepliesList`, reply nodes have
/// `EntriesList`. The [`Dlg`] struct handles serializing the correct field
/// name based on position.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(Comment, wire = String, read_only_dead = "the label string does not exist anywhere in the engine binary, so no read path can name it", unexamined)]
pub struct DlgNode {
    /// Lip-sync animations (`AnimList`).
    #[gff(AnimList, unexamined, list = DlgAnimation, element_id = 0)]
    pub animations: Vec<DlgAnimation>,
    /// Localized display text (`Text`).
    #[gff(Text, unexamined)]
    pub text: GffLocalizedString,
    /// Script to run when this node fires (`Script`).
    #[gff(Script, unexamined)]
    pub script: ResRef,
    /// Speaker tag override (`Speaker`).
    /// Vanilla leaves the label out where it would be the empty string the
    /// read substitutes.
    #[gff(Speaker, stamped, omit = audited_constant(1167))]
    pub speaker: String,
    /// Wait flags (`WaitFlags`).
    #[gff(WaitFlags, stamped)]
    pub wait_flags: u32,
    /// Journal quest tag (`Quest`).
    #[gff(Quest, stamped)]
    pub quest: String,
    /// Journal quest entry ID (`QuestEntry`).
    #[gff(QuestEntry, stamped)]
    pub quest_entry: u32,
    /// Plot index (`PlotIndex`).
    #[gff(PlotIndex, stamped)]
    pub plot_index: i32,
    /// Plot XP percentage (`PlotXPPercentage`).
    #[gff(PlotXPPercentage, stamped)]
    pub plot_xp_percentage: f32,
    /// Delay in milliseconds (`Delay`). The sentinel value `0xFFFFFFFF` instructs the engine to read from the root `delay_entry` / `delay_reply` instead and modulate `wait_flags`. With no sound and parent delay 0, the node terminates instantly.
    #[gff(Delay, stamped)]
    pub delay: u32,
    /// Fade type (`FadeType`).
    #[gff(FadeType, stamped)]
    pub fade_type: u8,
    /// Fade color as RGB floats (`FadeColor`). GFF Vector3 type. Discarded if `FadeType` is 0.
    #[gff(FadeColor, stamped = [0.0, 0.0, 0.0])]
    pub fade_color: [f32; 3],
    /// Fade delay in seconds (`FadeDelay`). Discarded if `FadeType` is 0.
    #[gff(FadeDelay, stamped)]
    pub fade_delay: f32,
    /// Fade length in seconds (`FadeLength`). Discarded if `FadeType` is 0.
    #[gff(FadeLength, stamped)]
    pub fade_length: f32,
    /// Sound resref (`Sound`). If playback fails, the engine falls back to `vo_resref`.
    #[gff(Sound, unexamined)]
    pub sound: ResRef,
    /// Voice-over resref (`VO_ResRef`). Played as a fallback when `sound` fails to execute.
    #[gff(VO_ResRef, stamped)]
    pub vo_resref: ResRef,
    /// Sound-presence bitmask (`SoundExists`).
    ///
    /// A bitmask rather than a flag, which is why it is a byte. An absent one
    /// resolves to [`SOUND_EXISTS_ABSENT`], a value a boolean could not carry,
    /// and the engine forces it to `0` at runtime when both `Sound` and
    /// `VO_ResRef` fail to resolve.
    #[gff(SoundExists, stamped = 128)]
    pub sound_exists: u8,
    /// Listener tag override (`Listener`).
    #[gff(Listener, stamped)]
    pub listener: String,
    /// Camera angle preset (`CameraAngle`).
    #[gff(CameraAngle, stamped)]
    pub camera_angle: u32,
    /// Static camera ID (`CameraID`). Ignored by engine unless `CameraAngle` is 6.
    #[gff(CameraID, stamped)]
    pub camera_id: i32,
    /// Camera height offset (`CamHeightOffset`).
    #[gff(CamHeightOffset, stamped)]
    pub cam_height_offset: f32,
    /// Target height offset (`TarHeightOffset`).
    #[gff(TarHeightOffset, stamped)]
    pub tar_height_offset: f32,
    /// Camera animation ID (`CameraAnimation`).
    #[gff(CameraAnimation, stamped)]
    pub camera_animation: u16,
    /// Camera video effect (`CamVidEffect`).
    #[gff(CamVidEffect, stamped = -1)]
    pub cam_vid_effect: i32,
    /// Camera field of view (`CamFieldOfView`). Aggressively validated; the engine forces this to `-1.0` if the field is missing or explicitly negative.
    #[gff(CamFieldOfView, stamped = -1.0)]
    pub cam_field_of_view: f32,

    // --- Links to other nodes ---
    /// Links to the next nodes. For entry nodes these point into `ReplyList`;
    /// for reply nodes they point into `EntryList`.
    ///
    /// No `#[gff]`, because the label is the list's rather than this type's:
    /// it is declared on [`DlgNodeRepliesTail`] and [`DlgNodeEntriesTail`],
    /// and both codec halves are this type's for the same reason.
    pub links: Vec<DlgLink>,
}

impl DlgNode {
    /// Reads one node element, from whichever list holds it.
    ///
    /// The role decides one label and nothing else: an entry node's links sit
    /// under `RepliesList` and a reply node's under `EntriesList`. Everything
    /// above that is the same twenty-six declarations, which is why the
    /// schema reaches one array from both lists rather than holding two.
    fn read_node(structure: &GffStruct, link_label: &str) -> Self {
        let links = match structure.field(link_label) {
            Some(GffValue::List(elements)) => elements.iter().map(DlgLink::read_link).collect(),
            _ => Vec::new(),
        };
        Self {
            links,
            ..Self::read_declared(structure)
        }
    }

    /// Writes one node element under the label its list gives it.
    fn write_node(
        &self,
        structure: &mut GffStruct,
        link_label: GffLabel,
        links_carry_display_inactive: bool,
    ) {
        self.write_declared(structure);
        let elements: Vec<GffStruct> = self
            .links
            .iter()
            .enumerate()
            .map(|(index, link)| {
                let mut element = GffStruct::new(i32::try_from(index).unwrap_or(0));
                link.write_link(&mut element, links_carry_display_inactive);
                element
            })
            .collect();
        upsert_field(structure, link_label, GffValue::List(elements));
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
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(NumWords, wire = u32, read_only_dead = "the label string does not exist anywhere in the engine binary, so no read path can name it", unexamined)]
#[gff_entry(VO_ID, wire = String, read_only_dead = "the label string does not exist anywhere in the engine binary, so no read path can name it", unexamined)]
pub struct Dlg {
    /// Camera model resref (`CameraModel`).
    #[gff(CameraModel, stamped)]
    pub camera_model: ResRef,
    /// Delay before entry lines in ms (`DelayEntry`). If missing, safely defaults to 0.
    #[gff(DelayEntry, stamped)]
    pub delay_entry: u32,
    /// Delay before reply lines in ms (`DelayReply`). If missing, safely defaults to 0.
    #[gff(DelayReply, stamped)]
    pub delay_reply: u32,
    /// End-conversation script (`EndConversation`). Fallback to empty string `""` if missing.
    #[gff(EndConversation, stamped)]
    pub end_conversation: ResRef,
    /// End-conversation-abort script (`EndConverAbort`). Fallback to empty string `""` if missing.
    #[gff(EndConverAbort, stamped)]
    pub end_conver_abort: ResRef,
    /// Skippable flag (`Skippable`). Explicitly defaults to `1` (True) if missing.
    #[gff(Skippable, stamped = true)]
    pub skippable: bool,
    /// Conversation type (`ConversationType`). `0` = Cinematic, `1` = Computer, `2` = Special. The Cinematic variant explicitly unstealths the entire party at runtime.
    #[gff(ConversationType, stamped)]
    pub conversation_type: i32,
    /// Computer type (`ComputerType`). Ignored by engine unless `ConversationType` is 1.
    #[gff(ComputerType, stamped)]
    pub computer_type: u8,
    /// Ambient music track (`AmbientTrack`). Fallback to empty string `""` if missing.
    #[gff(AmbientTrack, stamped)]
    pub ambient_track: ResRef,
    /// Unequip-items flag (`UnequipItems`).
    #[gff(UnequipItems, stamped)]
    pub unequip_items: bool,
    /// Unequip-head-item flag (`UnequipHItem`).
    #[gff(UnequipHItem, stamped)]
    pub unequip_h_item: bool,
    /// Animated-cutscene flag (`AnimatedCut`). When non-zero, the engine forces a global unpauseable state for the duration of the conversation.
    #[gff(AnimatedCut, stamped)]
    pub animated_cut: bool,
    /// Old-hit-check flag (`OldHitCheck`).
    #[gff(OldHitCheck, stamped)]
    pub old_hit_check: bool,
    /// Entry nodes (NPC dialogue lines).
    #[gff(
        EntryList,
        unexamined,
        list = DlgNode,
        element_extra = DlgNodeRepliesTail,
        element_id = positional,
        manual_read,
        manual_write
    )]
    pub entries: Vec<DlgNode>,
    /// Reply nodes (PC dialogue choices).
    #[gff(
        ReplyList,
        unexamined,
        list = DlgNode,
        element_extra = DlgNodeEntriesTail,
        element_id = positional,
        manual_read,
        manual_write
    )]
    pub replies: Vec<DlgNode>,
    /// Starting links (point into `entries` by index).
    #[gff(
        StartingList,
        unexamined,
        list = DlgLink,
        element_id = positional,
        manual_read,
        manual_write
    )]
    pub starting_list: Vec<DlgLink>,
    /// Cutscene stunt actors.
    #[gff(StuntList, unexamined, list = DlgStunt, element_id = 0)]
    pub stunt_list: Vec<DlgStunt>,
}

impl Dlg {
    /// Creates an empty DLG value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed DLG data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`DlgError::UnsupportedFileType`] when the container is not a
    /// `DLG ` or a bare `GFF `.
    pub fn from_gff(gff: &Gff) -> Result<Self, DlgError> {
        if gff.file_type != <Dlg as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(DlgError::UnsupportedFileType(gff.file_type));
        }
        let root = &gff.root;
        let nodes = |label: &str, link_label: &'static str| match root.field(label) {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(|element| DlgNode::read_node(element, link_label))
                .collect(),
            _ => Vec::new(),
        };
        Ok(Self {
            starting_list: match root.field("StartingList") {
                Some(GffValue::List(elements)) => elements.iter().map(DlgLink::read_link).collect(),
                _ => Vec::new(),
            },
            entries: nodes("EntryList", "RepliesList"),
            replies: nodes("ReplyList", "EntriesList"),
            ..Self::read_declared(root)
        })
    }

    /// Converts this typed DLG value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);

        // A link's own list decides one of its labels and a node's decides
        // one of its, which no declaration form states, so the three lists
        // that carry either are written here.
        let links: Vec<GffStruct> = self
            .starting_list
            .iter()
            .enumerate()
            .map(|(index, link)| {
                let mut element = GffStruct::new(i32::try_from(index).unwrap_or(0));
                link.write_link(&mut element, false);
                element
            })
            .collect();
        upsert_field(&mut root, gff_label!("StartingList"), GffValue::List(links));

        for (label, link_label, nodes, display_inactive) in [
            (
                gff_label!("EntryList"),
                gff_label!("RepliesList"),
                &self.entries,
                true,
            ),
            (
                gff_label!("ReplyList"),
                gff_label!("EntriesList"),
                &self.replies,
                false,
            ),
        ] {
            let elements: Vec<GffStruct> = nodes
                .iter()
                .enumerate()
                .map(|(index, node)| {
                    let mut element = GffStruct::new(i32::try_from(index).unwrap_or(0));
                    node.write_node(&mut element, link_label, display_inactive);
                    element
                })
                .collect();
            upsert_field(&mut root, label, GffValue::List(elements));
        }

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
///
/// # Errors
///
/// [`DlgError::Gff`] when the stream is not a readable GFF, and
/// [`DlgError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_dlg<R: Read>(reader: &mut R) -> Result<Dlg, DlgError> {
    let gff = read_gff(reader)?;
    Dlg::from_gff(&gff)
}

/// Reads typed DLG data directly from bytes.
///
/// # Errors
///
/// [`DlgError::Gff`] when `bytes` are not a readable GFF, and
/// [`DlgError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_dlg_from_bytes(bytes: &[u8]) -> Result<Dlg, DlgError> {
    let gff = read_gff_from_bytes(bytes)?;
    Dlg::from_gff(&gff)
}

/// Authors the DLG file the typed view describes, into a writer.
///
/// # Errors
///
/// [`DlgError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, dlg))
)]
pub fn author_dlg<W: Write>(writer: &mut W, dlg: &Dlg) -> Result<(), DlgError> {
    let gff = dlg.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the DLG file the typed view describes, as bytes.
///
/// # Errors
///
/// [`DlgError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(dlg)))]
pub fn author_dlg_to_vec(dlg: &Dlg) -> Result<Vec<u8>, DlgError> {
    let mut cursor = Cursor::new(Vec::new());
    author_dlg(&mut cursor, dlg)?;
    Ok(cursor.into_inner())
}

// =========================================================================
// Leaf sub-schemas (no nested children)
// =========================================================================

// =========================================================================
// Node sub-schemas (reference leaf schemas)
// =========================================================================

#[cfg(test)]
mod tests {
    use rakata_formats::schema::{HasSchema, Shape};

    /// One link written into a struct of its own, with the role its list
    /// gives it.
    macro_rules! written_link {
        ($value:expr, $carries:expr) => {{
            let mut structure = GffStruct::new(0);
            $value.write_link(&mut structure, $carries);
            structure
        }};
    }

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
        assert!(written_link!(cleared, true)
            .field("DisplayInactive")
            .is_none());

        let set = DlgLink {
            display_inactive: true,
            ..DlgLink::default()
        };
        let written = written_link!(set, true);
        assert_eq!(written.field("DisplayInactive"), Some(&GffValue::UInt8(1)));
        assert!(DlgLink::read_link(&written).display_inactive);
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
            GffValue::LocalizedString(GffLocalizedString::new(rakata_core::StrRef::from_raw(
                50000,
            ))),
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
            GffValue::LocalizedString(GffLocalizedString::new(rakata_core::StrRef::from_raw(
                50001,
            ))),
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
        let bytes = author_dlg_to_vec(&dlg).expect("write succeeds");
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

        let bytes = author_dlg_to_vec(&dlg).expect("write succeeds");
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

        let bytes = author_dlg_to_vec(&dlg).expect("write succeeds");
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

        let via_typed = author_dlg_to_vec(&dlg).expect("typed write succeeds");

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
        let mut labels: Vec<&str> = Dlg::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in DLG schema");
    }

    /// One node type serving two lists, which is the whole point of the
    /// element extra: both reach the same twenty-six and differ by the label
    /// their links sit under.
    #[test]
    fn the_two_node_lists_share_one_element_array() {
        let element_of = |label: &str| {
            let Shape::List { element, .. } = Dlg::schema()
                .iter()
                .find(|f| f.label.as_str() == label)
                .expect("declared")
                .shape
            else {
                panic!("{label} is a list");
            };
            element
        };
        let entries = element_of("EntryList");
        let replies = element_of("ReplyList");
        assert_eq!(entries.len(), 2, "the node's own part, then its list label");
        assert!(
            std::ptr::eq(entries[0], replies[0]),
            "the twenty-six are one array reached twice, not two copies"
        );
        assert_eq!(entries[0].len(), 26);
        assert_eq!(
            entries[1]
                .iter()
                .map(|f| f.label.as_str())
                .collect::<Vec<_>>(),
            ["RepliesList"]
        );
        assert_eq!(
            replies[1]
                .iter()
                .map(|f| f.label.as_str())
                .collect::<Vec<_>>(),
            ["EntriesList"]
        );
    }

    /// Only a reply link carries the flag, and the link type is shared by
    /// three lists, so declaring it on the element type would put it in files
    /// that never hold it.
    #[test]
    fn only_the_replies_list_declares_display_inactive() {
        let labels = |parts: &[&'static [rakata_formats::schema::Field]]| {
            parts
                .iter()
                .flat_map(|part| part.iter())
                .map(|f| f.label.as_str())
                .collect::<Vec<_>>()
        };
        assert!(!labels(DlgLink::PARTS).contains(&"DisplayInactive"));

        let Shape::List { element, .. } = DlgNodeRepliesTail::SCHEMA[0].shape else {
            panic!("RepliesList is a list");
        };
        assert!(labels(element).contains(&"DisplayInactive"));

        let Shape::List { element, .. } = DlgNodeEntriesTail::SCHEMA[0].shape else {
            panic!("EntriesList is a list");
        };
        assert!(!labels(element).contains(&"DisplayInactive"));
    }
}
