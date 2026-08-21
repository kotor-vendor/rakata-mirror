//! Door placements in a GIT.

use rakata_core::{ResRef, StrRef};
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffLocalizedString, GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::shared::{
    CommonTrapScripts, LockState, ObjectId, Placement, SavedPortrait, SavingThrows, TrapDefaults,
    TrapSettings, PORTRAIT_ID_USE_RESREF, SCRIPT_SLOT_SEED,
};
use rakata_formats::gff::{
    get_bool, get_f32, get_i16, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff_label;

/// A door instance placed in the area (struct type 8).
///
/// Doors use `Bearing` for orientation and `X`/`Y`/`Z` for position (not
/// `XPosition`/`YPosition`/`ZPosition`).
///
/// Unlike [`GitWaypoint`](super::GitWaypoint), a static door placement genuinely does resolve its
/// `TemplateResRef` against a `.utd` blueprint, and it carries the same
/// transition group a trigger does. This type modelled neither for a while,
/// which meant round-tripping any vanilla module returned doors with no
/// blueprint to instantiate from and no tag to reference. See
/// `docs/src/formats/gff/utd.md`'s "Save versus Template Load Paths".
///
/// ## `Tag` is dead here, and deliberately unmodelled
///
/// A templated door takes its tag from the `.utd` blueprint and the
/// placement's copy has no overlay to win through, so setting one is a modder
/// trap rather than a harmless leftover: nothing happens, silently.
///
/// `docs/src/architecture.md` uses exactly this field as its worked example of
/// the projection rule's "at that path is the whole test", and
/// `docs/src/formats/gff/git.md` covers the consequence, that two placements
/// sharing a blueprint end up with the same tag -- for every templated object
/// type, not only doors. Filed as #46.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitDoor {
    /// Template resref (`TemplateResRef`), resolved against a `.utd`.
    pub template_resref: ResRef,
    /// Position and facing (`X`, `Y`, `Z`, `Bearing`).
    pub placement: Placement,
    /// Destination module for a transition door (`LinkedToModule`).
    pub linked_to_module: ResRef,
    /// Destination object tag within that module (`LinkedTo`).
    pub linked_to: String,
    /// What [`Self::linked_to`] names (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// Player-facing name of the destination (`TransitionDestin`).
    pub transition_destination: GffLocalizedString,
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

impl GitDoor {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            placement: Placement::read(|label| get_f32(s, label)),
            linked_to_module: get_resref(s, "LinkedToModule").unwrap_or_default(),
            linked_to: get_string(s, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(s, "LinkedToFlags").unwrap_or(0),
            transition_destination: get_locstring(s, "TransitionDestin")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            appearance: get_u32(s, "Appearance").unwrap_or(0),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(8);
        upsert_field(
            &mut s,
            gff_label!("TemplateResRef"),
            GffValue::ResRef(self.template_resref),
        );
        self.placement
            .write(|label, value| upsert_field(&mut s, label, value));
        upsert_field(
            &mut s,
            gff_label!("LinkedToModule"),
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedTo"),
            GffValue::String(self.linked_to.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToFlags"),
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut s,
            gff_label!("TransitionDestin"),
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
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

/// GIT `Door List` entry child schema (struct type 8).
pub(crate) static DOOR_LIST_CHILDREN: &[FieldSchema] = &[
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
    // Legitimate content in every vanilla door placement, and read by
    // nothing: the tag comes from the `.utd` blueprint with no overlay.
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "a templated placement takes its tag from the blueprint, which the placement cannot override",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TransitionDestin",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("utt.md: TransitionDestin reads unconditionally regardless of source struct and carries over the object's own current value, an empty localized string from construction")),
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
        label: "DisarmDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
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
        label: "GenericType",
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
        label: "LoadScreenID",
        expected_type: GffType::UInt16,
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
        label: "OnClick",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnClosed",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDamaged",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDeath",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDialog",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDisarm",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnFailToOpen",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnLock",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnMeleeAttacked",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnOpen",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnSpellCastAt",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnTrapTriggered",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnUnlock",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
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
        label: "OpenState",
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
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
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
            DocCitation::new("utd.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same as \
UTC/UTT/UTP; there is a single read site for doors, so this is the one and only default"),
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
        label: "SecretDoorDC",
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
        label: "TrapDetectDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapDetectable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapDisarmable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapFlag",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapOneShot",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), DocCitation::new("utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does")),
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

// Doors as stored inside a save game.
//
// A savegame door carries the whole object inline rather than pointing at a
// `.utd`, so the fields here are the ones a blueprint would have supplied plus
// the runtime state it has no place for. See
// `docs/src/formats/save/index.md` for the template-versus-snapshot rule, and
// its object position table for why doors spell position `X`/`Y`/`Z` with a
// `Bearing` where creatures and triggers use `XPosition` and a three-component
// orientation. That page lists all four naming styles; each saved type carries
// its own rather than sharing a position block that would need telling which
// dialect to write.
//
// ## What is not modelled
//
// `ActionList`, `EffectList`, `VarTable` and `SWVarTable` are live runtime
// state whose layouts are only partly audited, and they are skipped for the
// same reason [`SavedCreature`](crate::saved_creature::SavedCreature) skips
// them: a typed view models what it enumerates and drops the rest, and
// byte-exact preservation stays with the raw
// [`Gff`](rakata_formats::Gff) tree.

/// A door as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedDoor {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    pub object_id: ObjectId,

    /// Appearance row (`Appearance`), into `genericdoors.2da`.
    pub appearance: u32,
    /// Generic door type (`GenericType`).
    pub generic_type: u8,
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

    /// Open / closed / destroyed state (`OpenState`).
    pub open_state: u8,
    /// Lock state (`Lockable`, `Locked`, `KeyName`, ...).
    pub lock: LockState,
    /// DC to spot a secret door (`SecretDoorDC`). Doors only.
    pub secret_door_dc: u8,

    /// Trap configuration (`TrapDetectable`, `TrapDetectDC`, ...).
    pub trap: TrapSettings,

    /// Area transition target tag (`LinkedTo`).
    pub linked_to: String,
    /// Transition kind (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// Target module for a cross-module transition (`LinkedToModule`).
    pub linked_to_module: ResRef,
    /// Transition tooltip text (`TransitionDestin`).
    pub transition_destin: GffLocalizedString,
    /// Load screen shown across the transition (`LoadScreenID`).
    pub load_screen_id: u16,

    /// Attached conversation (`Conversation`).
    pub conversation: ResRef,

    /// The twelve script hooks shared with doors, placeables and their
    /// blueprints (`OnClosed`, `OnDamaged`, ...).
    pub scripts: CommonTrapScripts,

    /// `OnClick`.
    pub on_click: ResRef,
    /// `OnDialog`.
    pub on_dialog: ResRef,
    /// `OnFailToOpen`.
    pub on_fail_to_open: ResRef,
}

impl SavedDoor {
    /// Creates an empty saved door.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one saved `Door List` element.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(structure),

            appearance: get_u32(structure, "Appearance").unwrap_or(0),
            generic_type: get_u8(structure, "GenericType").unwrap_or(0),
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

            open_state: get_u8(structure, "OpenState").unwrap_or(0),
            lock: LockState::read(
                |label| get_bool(structure, label),
                |label| get_string(structure, label),
                |label| get_u8(structure, label),
            ),
            secret_door_dc: get_u8(structure, "SecretDoorDC").unwrap_or(0),

            trap: TrapSettings::read(
                TrapDefaults::DOOR,
                |label| get_bool(structure, label),
                |label| get_u8(structure, label),
            ),

            linked_to: get_string(structure, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(structure, "LinkedToFlags").unwrap_or(0),
            linked_to_module: get_resref(structure, "LinkedToModule").unwrap_or_default(),
            transition_destin: get_locstring(structure, "TransitionDestin")
                .cloned()
                .unwrap_or_default(),
            load_screen_id: get_u16(structure, "LoadScreenID").unwrap_or(0),

            conversation: get_resref(structure, "Conversation").unwrap_or_default(),

            // Seeded, not empty. `CSWSArea::LoadDoors` runs every placed
            // door through the real constructor before it looks at
            // `UseTemplates`, so a save-restored door starts from the same
            // object a templated one does, with all fifteen script slots
            // already holding the literal `default`.
            scripts: CommonTrapScripts::read(SCRIPT_SLOT_SEED, |label| {
                get_resref(structure, label)
            }),
            on_click: get_resref(structure, "OnClick").unwrap_or(SCRIPT_SLOT_SEED),
            on_dialog: get_resref(structure, "OnDialog").unwrap_or(SCRIPT_SLOT_SEED),
            on_fail_to_open: get_resref(structure, "OnFailToOpen").unwrap_or(SCRIPT_SLOT_SEED),
        }
    }

    /// Writes this door back into a `Door List` element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("door index fits i32"));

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
            gff_label!("GenericType"),
            GffValue::UInt8(self.generic_type),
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
            gff_label!("OpenState"),
            GffValue::UInt8(self.open_state),
        );
        self.lock
            .write(|label, value| upsert_field(&mut s, label, value));
        upsert_field(
            &mut s,
            gff_label!("SecretDoorDC"),
            GffValue::UInt8(self.secret_door_dc),
        );

        self.trap
            .write(|label, value| upsert_field(&mut s, label, value));

        upsert_field(
            &mut s,
            gff_label!("LinkedTo"),
            GffValue::String(self.linked_to.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToFlags"),
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToModule"),
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut s,
            gff_label!("TransitionDestin"),
            GffValue::LocalizedString(self.transition_destin.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LoadScreenID"),
            GffValue::UInt16(self.load_screen_id),
        );

        upsert_field(
            &mut s,
            gff_label!("Conversation"),
            GffValue::ResRef(self.conversation),
        );

        self.scripts
            .write(|label, value| upsert_field(&mut s, label, value));
        upsert_field(
            &mut s,
            gff_label!("OnClick"),
            GffValue::ResRef(self.on_click),
        );
        upsert_field(
            &mut s,
            gff_label!("OnDialog"),
            GffValue::ResRef(self.on_dialog),
        );
        upsert_field(
            &mut s,
            gff_label!("OnFailToOpen"),
            GffValue::ResRef(self.on_fail_to_open),
        );

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::TrapCore;

    fn sample() -> SavedDoor {
        SavedDoor {
            tag: "sec_door_01".to_string(),
            object_id: ObjectId::new(0x8000_0031),
            appearance: 12,
            generic_type: 3,
            portrait: SavedPortrait::Id(42),
            placement: Placement {
                x: 12.5,
                y: -3.0,
                bearing: 1.57,
                ..Placement::default()
            },
            current_hp: 40,
            hp: 60,
            lock: LockState {
                locked: true,
                open_lock_dc: 25,
                key_name: "sec_key".to_string(),
                ..LockState::default()
            },
            trap: TrapSettings {
                core: TrapCore {
                    detectable: true,
                    trap_type: 4,
                    ..TrapCore::default()
                },
                detect_dc: 15,
                ..TrapSettings::default()
            },
            linked_to: "wp_exit".to_string(),
            load_screen_id: 7,
            scripts: CommonTrapScripts {
                on_open: ResRef::new("k_door_open").expect("valid resref"),
                ..CommonTrapScripts::default()
            },
            ..SavedDoor::default()
        }
    }

    #[test]
    fn round_trips_through_a_list_element() {
        let door = sample();

        let parsed = SavedDoor::from_struct(&door.to_struct(0));

        assert_eq!(parsed, door);
    }

    #[test]
    fn a_portrait_id_does_not_gain_a_portrait_resref() {
        // The two fields are complementary in every save; writing both back
        // would put a field on the object the engine never wrote there.
        let written = sample().to_struct(0);

        assert!(written.field("PortraitId").is_some());
        assert!(written.field("Portrait").is_none());
    }

    #[test]
    fn a_portrait_resref_survives_the_round_trip() {
        let door = SavedDoor {
            portrait: SavedPortrait::ResRef(ResRef::new("po_pdoor").expect("valid resref")),
            ..sample()
        };

        let written = door.to_struct(0);
        assert!(written.field("PortraitId").is_none());
        assert_eq!(SavedDoor::from_struct(&written).portrait, door.portrait);
    }

    #[test]
    fn an_absent_portrait_reads_as_the_engine_default() {
        // Both fields absent, which is the one state the absent-defaults
        // guard cannot reach: it drops a single label per probe, so dropping
        // `PortraitId` leaves `Portrait` behind and the reader takes the
        // resref branch instead of its fallback.
        let parsed = SavedDoor::from_struct(&GffStruct::new(0));

        assert_eq!(parsed.portrait, SavedPortrait::Id(PORTRAIT_ID_USE_RESREF));
    }
}
