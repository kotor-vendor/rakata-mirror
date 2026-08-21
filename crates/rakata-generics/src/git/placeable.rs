//! Placeable placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffLocalizedString, GffStruct, GffValue,
};

use super::item::SavedItem;
use super::object_id_or_invalid;
use crate::shared::{
    CommonTrapScripts, LockState, ObjectId, Placement, SavedPortrait, SavingThrows, TrapDefaults,
    TrapSettings, PORTRAIT_ID_USE_RESREF,
};
use rakata_formats::gff::{
    get_bool, get_f32, get_i16, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32,
    get_u8, upsert_field,
};
use rakata_formats::gff_label;

/// A placeable instance placed in the area (struct type 9).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitPlaceable {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Position and facing (`X`, `Y`, `Z`, `Bearing`).
    pub placement: Placement,
    /// Visual model override (`Appearance`).
    ///
    /// Read on a sparse placement as well as a saved one: `LoadDoor` and
    /// `LoadPlaceable` are the same field readers whichever path calls them,
    /// so a template-referencing placement carrying its own `Appearance` has
    /// that value read as an override on top of the blueprint's. Read as a
    /// DWORD and truncated to a byte, which for a door keys `doortypes.2da`'s
    /// model columns. Defaults to `0` when absent.
    pub appearance: u32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: ObjectId,
}

impl GitPlaceable {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            placement: Placement::read(|label| get_f32(s, label)),
            appearance: get_u32(s, "Appearance").unwrap_or(0),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(9);
        upsert_field(
            &mut s,
            gff_label!("TemplateResRef"),
            GffValue::ResRef(self.template_resref),
        );
        self.placement
            .write(|label, value| upsert_field(&mut s, label, value));
        upsert_field(
            &mut s,
            gff_label!("Appearance"),
            GffValue::UInt32(self.appearance),
        );
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        s
    }
}

/// GIT `Placeable List` entry child schema (struct type 9).
pub(crate) static PLACEABLE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Appearance",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0x7F00_0000),
            DocCitation::new("git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Animation",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AutoRemoveKey",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "BodyBag",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CloseLockDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Commandable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Conversation",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CurrentHP",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DieWhenEmpty",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DisarmDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Faction",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Fort",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "GroundPile",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "HP",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Hardness",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "HasInventory",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "IsBodyBag",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "IsBodyBagVisible",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "IsCorpse",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "KeyName",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "KeyRequired",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LightState",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LocName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Lockable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Locked",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Min1HP",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnClosed",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDamaged",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDeath",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDialog",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDisarm",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnEndDialogue",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnInvDisturbed",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnLock",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnMeleeAttacked",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnOpen",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnSpellCastAt",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnTrapTriggered",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnUnlock",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnUsed",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Open",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OpenLockDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PartyInteract",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Plot",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Portrait",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF which routes to the string Portrait branch, and Portrait itself defaults to an empty resref when also absent")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PortraitId",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(PORTRAIT_ID_USE_RESREF),
            DocCitation::new("utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same \
unconditional literal UTC and UTT use for the same field"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Ref",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Static",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapDetectDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapDetectable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapDisarmable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapFlag",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapOneShot",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), DocCitation::new("utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Useable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Will",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

// =========================================================================
// The saved form
// =========================================================================

// Placeables as stored inside a save game.
//
// A savegame placeable carries the whole object inline rather than referencing
// a `.utp`, container contents included. See
// `docs/src/formats/save/index.md` for the template-versus-snapshot rule.
//
// ## `ItemList` tracks contents, not capacity
//
// The engine writes a placeable's `ItemList` only when the container
// actually holds something. Across the fixture saves no `ItemList` is
// present-but-empty, and plenty of placeables flag `HasInventory` while
// carrying no `ItemList` at all, so presence follows the contents rather
// than the flag. An empty [`Vec`] therefore writes no field, which is what
// keeps an empty footlocker from gaining one it never had.
//
// ## What is not modelled
//
// `ActionList`, `EffectList`, `VarTable` and `SWVarTable` are live runtime
// state whose layouts are only partly audited, and they are skipped for the
// same reason [`SavedCreature`](crate::saved_creature::SavedCreature) skips
// them.

/// A placeable as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedPlaceable {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    pub object_id: ObjectId,

    /// Appearance row (`Appearance`), into `placeables.2da`.
    pub appearance: u32,
    /// Current animation state (`Animation`).
    pub animation: i32,
    /// Displayed name (`LocName`).
    pub loc_name: GffLocalizedString,
    /// Description (`Description`).
    pub description: GffLocalizedString,
    /// Portrait, in whichever of its two forms the object uses.
    pub portrait: SavedPortrait,

    /// Position and facing (`X`, `Y`, `Z`, `Bearing`).
    pub placement: Placement,

    /// Current hit points (`CurrentHP`).
    pub current_hp: i16,
    /// Maximum hit points (`HP`).
    pub hp: i16,
    /// Damage reduction (`Hardness`).
    pub hardness: u8,
    /// Saving throws (`Fort`, `Ref`, `Will`).
    pub saves: SavingThrows,
    /// Cannot be reduced below 1 HP (`Min1HP`).
    pub min1_hp: bool,
    /// Plot flag (`Plot`).
    pub plot: bool,
    /// Static, non-interactive geometry (`Static`).
    pub is_static: bool,
    /// Accepts scripted commands (`Commandable`).
    pub commandable: bool,
    /// Faction id (`Faction`).
    pub faction: u32,

    /// Can be interacted with at all (`Useable`).
    pub useable: bool,
    /// Party members may use it directly (`PartyInteract`).
    pub party_interact: bool,
    /// Currently open (`Open`).
    pub open: bool,
    /// Light state (`LightState`).
    pub light_state: u8,

    /// Holds an inventory (`HasInventory`).
    pub has_inventory: bool,
    /// Destroy the object once emptied (`DieWhenEmpty`).
    pub die_when_empty: bool,
    /// Renders as a loose pile rather than a container (`GroundPile`).
    pub ground_pile: bool,
    /// Body-bag row (`BodyBag`).
    pub body_bag: u8,
    /// Is a body bag (`IsBodyBag`).
    pub is_body_bag: bool,
    /// Body bag is visible (`IsBodyBagVisible`).
    pub is_body_bag_visible: bool,
    /// Is a corpse (`IsCorpse`).
    pub is_corpse: bool,
    /// Container contents (`ItemList`). Empty writes no field at all.
    pub items: Vec<SavedItem>,

    /// Lock state (`Lockable`, `Locked`, `KeyName`, ...).
    pub lock: LockState,

    /// Trap configuration (`TrapDetectable`, `TrapDetectDC`, ...).
    pub trap: TrapSettings,

    /// Attached conversation (`Conversation`).
    pub conversation: ResRef,

    /// The twelve script hooks shared with doors, placeables and their
    /// blueprints (`OnClosed`, `OnDamaged`, ...).
    pub scripts: CommonTrapScripts,

    /// `OnDialog`.
    pub on_dialog: ResRef,
    /// `OnEndDialogue`.
    pub on_end_dialogue: ResRef,
    /// `OnInvDisturbed`.
    pub on_inv_disturbed: ResRef,
    /// `OnUsed`.
    pub on_used: ResRef,
}

impl SavedPlaceable {
    /// Creates an empty saved placeable.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one saved `Placeable List` element.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(structure),

            appearance: get_u32(structure, "Appearance").unwrap_or(0),
            animation: get_i32(structure, "Animation").unwrap_or(0),
            loc_name: get_locstring(structure, "LocName")
                .cloned()
                .unwrap_or_default(),
            description: get_locstring(structure, "Description")
                .cloned()
                .unwrap_or_default(),
            portrait: SavedPortrait::read(
                |label| get_resref(structure, label),
                |label| get_u16(structure, label),
            ),

            placement: Placement::read(|label| get_f32(structure, label)),

            current_hp: get_i16(structure, "CurrentHP").unwrap_or(0),
            hp: get_i16(structure, "HP").unwrap_or(0),
            hardness: get_u8(structure, "Hardness").unwrap_or(0),
            saves: SavingThrows::read(|label| get_u8(structure, label)),
            min1_hp: get_bool(structure, "Min1HP").unwrap_or(false),
            plot: get_bool(structure, "Plot").unwrap_or(false),
            is_static: get_bool(structure, "Static").unwrap_or(false),
            commandable: get_bool(structure, "Commandable").unwrap_or(false),
            faction: get_u32(structure, "Faction").unwrap_or(0),

            useable: get_bool(structure, "Useable").unwrap_or(false),
            party_interact: get_bool(structure, "PartyInteract").unwrap_or(false),
            open: get_bool(structure, "Open").unwrap_or(false),
            light_state: get_u8(structure, "LightState").unwrap_or(0),

            has_inventory: get_bool(structure, "HasInventory").unwrap_or(false),
            die_when_empty: get_bool(structure, "DieWhenEmpty").unwrap_or(false),
            ground_pile: get_bool(structure, "GroundPile").unwrap_or(false),
            body_bag: get_u8(structure, "BodyBag").unwrap_or(0),
            is_body_bag: get_bool(structure, "IsBodyBag").unwrap_or(false),
            is_body_bag_visible: get_bool(structure, "IsBodyBagVisible").unwrap_or(false),
            is_corpse: get_bool(structure, "IsCorpse").unwrap_or(false),
            items: match structure.field("ItemList") {
                Some(GffValue::List(entries)) => {
                    entries.iter().map(SavedItem::from_struct).collect()
                }
                _ => Vec::new(),
            },

            lock: LockState::read(
                |label| get_bool(structure, label),
                |label| get_string(structure, label),
                |label| get_u8(structure, label),
            ),

            trap: TrapSettings::read(
                TrapDefaults::PLACEABLE,
                |label| get_bool(structure, label),
                |label| get_u8(structure, label),
            ),

            conversation: get_resref(structure, "Conversation").unwrap_or_default(),

            scripts: CommonTrapScripts::read(ResRef::blank(), |label| get_resref(structure, label)),
            on_dialog: get_resref(structure, "OnDialog").unwrap_or_default(),
            on_end_dialogue: get_resref(structure, "OnEndDialogue").unwrap_or_default(),
            on_inv_disturbed: get_resref(structure, "OnInvDisturbed").unwrap_or_default(),
            on_used: get_resref(structure, "OnUsed").unwrap_or_default(),
        }
    }

    /// Writes this placeable back into a `Placeable List` element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("placeable index fits i32"));

        upsert_field(
            &mut s,
            gff_label!("Tag"),
            GffValue::String(self.tag.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );

        upsert_field(
            &mut s,
            gff_label!("Appearance"),
            GffValue::UInt32(self.appearance),
        );
        upsert_field(
            &mut s,
            gff_label!("Animation"),
            GffValue::Int32(self.animation),
        );
        upsert_field(
            &mut s,
            gff_label!("LocName"),
            GffValue::LocalizedString(self.loc_name.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("Description"),
            GffValue::LocalizedString(self.description.clone()),
        );
        self.portrait
            .write(|label, value| upsert_field(&mut s, label, value));

        self.placement
            .write(|label, value| upsert_field(&mut s, label, value));

        upsert_field(
            &mut s,
            gff_label!("CurrentHP"),
            GffValue::Int16(self.current_hp),
        );
        upsert_field(&mut s, gff_label!("HP"), GffValue::Int16(self.hp));
        upsert_field(
            &mut s,
            gff_label!("Hardness"),
            GffValue::UInt8(self.hardness),
        );
        self.saves
            .write(|label, value| upsert_field(&mut s, label, value));
        upsert_field(
            &mut s,
            gff_label!("Min1HP"),
            GffValue::UInt8(self.min1_hp.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Plot"),
            GffValue::UInt8(self.plot.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Static"),
            GffValue::UInt8(self.is_static.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Commandable"),
            GffValue::UInt8(self.commandable.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Faction"),
            GffValue::UInt32(self.faction),
        );

        upsert_field(
            &mut s,
            gff_label!("Useable"),
            GffValue::UInt8(self.useable.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("PartyInteract"),
            GffValue::UInt8(self.party_interact.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Open"),
            GffValue::UInt8(self.open.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("LightState"),
            GffValue::UInt8(self.light_state),
        );

        upsert_field(
            &mut s,
            gff_label!("HasInventory"),
            GffValue::UInt8(self.has_inventory.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("DieWhenEmpty"),
            GffValue::UInt8(self.die_when_empty.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("GroundPile"),
            GffValue::UInt8(self.ground_pile.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("BodyBag"),
            GffValue::UInt8(self.body_bag),
        );
        upsert_field(
            &mut s,
            gff_label!("IsBodyBag"),
            GffValue::UInt8(self.is_body_bag.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("IsBodyBagVisible"),
            GffValue::UInt8(self.is_body_bag_visible.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("IsCorpse"),
            GffValue::UInt8(self.is_corpse.into()),
        );
        // Presence tracks contents: an empty container has no ItemList at all.
        if !self.items.is_empty() {
            upsert_field(
                &mut s,
                gff_label!("ItemList"),
                GffValue::List(
                    self.items
                        .iter()
                        .enumerate()
                        .map(|(index, item)| item.to_struct(index))
                        .collect(),
                ),
            );
        }

        self.lock
            .write(|label, value| upsert_field(&mut s, label, value));

        self.trap
            .write(|label, value| upsert_field(&mut s, label, value));

        upsert_field(
            &mut s,
            gff_label!("Conversation"),
            GffValue::ResRef(self.conversation),
        );

        self.scripts
            .write(|label, value| upsert_field(&mut s, label, value));
        upsert_field(
            &mut s,
            gff_label!("OnDialog"),
            GffValue::ResRef(self.on_dialog),
        );
        upsert_field(
            &mut s,
            gff_label!("OnEndDialogue"),
            GffValue::ResRef(self.on_end_dialogue),
        );
        upsert_field(
            &mut s,
            gff_label!("OnInvDisturbed"),
            GffValue::ResRef(self.on_inv_disturbed),
        );
        upsert_field(&mut s, gff_label!("OnUsed"), GffValue::ResRef(self.on_used));

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::TrapCore;

    fn sample() -> SavedPlaceable {
        SavedPlaceable {
            tag: "footlocker01".to_string(),
            object_id: ObjectId::new(0x8000_0077),
            appearance: 68,
            portrait: SavedPortrait::Id(0),
            placement: Placement {
                x: 4.25,
                bearing: 2.5,
                ..Placement::default()
            },
            current_hp: 15,
            hp: 15,
            useable: true,
            has_inventory: true,
            lock: LockState {
                locked: true,
                open_lock_dc: 20,
                ..LockState::default()
            },
            trap: TrapSettings {
                core: TrapCore {
                    detectable: true,
                    trap_type: 2,
                    ..TrapCore::default()
                },
                ..TrapSettings::default()
            },
            scripts: CommonTrapScripts {
                on_open: ResRef::new("k_plc_open").expect("valid resref"),
                ..CommonTrapScripts::default()
            },
            ..SavedPlaceable::default()
        }
    }

    #[test]
    fn round_trips_through_a_list_element() {
        let placeable = sample();

        let parsed = SavedPlaceable::from_struct(&placeable.to_struct(0));

        assert_eq!(parsed, placeable);
    }

    #[test]
    fn an_empty_container_writes_no_item_list() {
        // The engine writes ItemList only when the container holds something,
        // so a flag with no contents must not conjure an empty list.
        let placeable = sample();
        assert!(placeable.has_inventory);
        assert!(placeable.items.is_empty());

        let written = placeable.to_struct(0);

        assert!(written.field("ItemList").is_none());
    }

    #[test]
    fn contents_survive_the_round_trip() {
        let placeable = SavedPlaceable {
            items: vec![SavedItem {
                tag: "g_i_credits001".to_string(),
                stack_size: 250,
                ..SavedItem::default()
            }],
            ..sample()
        };

        let parsed = SavedPlaceable::from_struct(&placeable.to_struct(0));

        assert_eq!(parsed.items, placeable.items);
    }
}
