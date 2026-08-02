//! Placeable placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{AbsentDefault, DefaultValue, FieldLife, FieldSchema, GffType},
    GffLocalizedString, GffStruct, GffValue,
};

use super::item::SavedItem;
use super::object_id_or_invalid;
use crate::gff_helpers::{
    get_bool, get_f32, get_i16, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32,
    get_u8, upsert_field,
};
use crate::shared::{ObjectId, SavedPortrait, TrapDefaults, TrapSettings, PORTRAIT_ID_USE_RESREF};

/// A placeable instance placed in the area (struct type 9).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitPlaceable {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Facing angle in radians (`Bearing`).
    pub bearing: f32,
    /// X position (`X`).
    pub x: f32,
    /// Y position (`Y`).
    pub y: f32,
    /// Z position (`Z`).
    pub z: f32,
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
            bearing: get_f32(s, "Bearing").unwrap_or(0.0),
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
            appearance: get_u32(s, "Appearance").unwrap_or(0),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(9);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "Bearing", GffValue::Single(self.bearing));
        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        upsert_field(&mut s, "Appearance", GffValue::UInt32(self.appearance));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id.get()));
        s
    }
}

/// GIT `Placeable List` entry child schema (struct type 9).
pub(crate) static PLACEABLE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Appearance",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0x7F00_0000),
            "git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms",
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Animation",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AutoRemoveKey",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "BodyBag",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "CloseLockDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Commandable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Conversation",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "CurrentHP",
        expected_type: GffType::Int16,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "DieWhenEmpty",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "DisarmDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Faction",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Fort",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "GroundPile",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "HP",
        expected_type: GffType::Int16,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Hardness",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "HasInventory",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "IsBodyBag",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "IsBodyBagVisible",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "IsCorpse",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "KeyName",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "KeyRequired",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LightState",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LocName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Lockable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Locked",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Min1HP",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnClosed",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDamaged",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDeath",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDialog",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDisarm",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnEndDialogue",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnInvDisturbed",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnLock",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnMeleeAttacked",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnOpen",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnSpellCastAt",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnTrapTriggered",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnUnlock",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnUsed",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Open",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OpenLockDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PartyInteract",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Plot",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Portrait",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF which routes to the string Portrait branch, and Portrait itself defaults to an empty resref when also absent"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PortraitId",
        expected_type: GffType::UInt16,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(PORTRAIT_ID_USE_RESREF),
            "utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same \
unconditional literal UTC and UTT use for the same field",
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Ref",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Static",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapDetectDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapDetectable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapDisarmable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapFlag",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapOneShot",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapType",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), "utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Useable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Will",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
];

// =========================================================================
// The saved form
// =========================================================================

// Placeables as stored inside a save game.
//
// A static `.git` placeable is a placement referencing a `.utp`. A savegame
// placeable carries the whole object inline, container contents included.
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

    /// World X position (`X`).
    pub x: f32,
    /// World Y position (`Y`).
    pub y: f32,
    /// World Z position (`Z`).
    pub z: f32,
    /// Facing, in radians (`Bearing`).
    pub bearing: f32,

    /// Current hit points (`CurrentHP`).
    pub current_hp: i16,
    /// Maximum hit points (`HP`).
    pub hp: i16,
    /// Damage reduction (`Hardness`).
    pub hardness: u8,
    /// Fortitude save (`Fort`).
    pub fortitude: u8,
    /// Reflex save (`Ref`).
    pub reflex: u8,
    /// Will save (`Will`).
    pub will: u8,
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

    /// Can be locked at all (`Lockable`).
    pub lockable: bool,
    /// Currently locked (`Locked`).
    pub locked: bool,
    /// DC to pick the lock (`OpenLockDC`).
    pub open_lock_dc: u8,
    /// DC to re-lock (`CloseLockDC`).
    pub close_lock_dc: u8,
    /// Key tag that opens this placeable (`KeyName`).
    pub key_name: String,
    /// A key is required regardless of lock DC (`KeyRequired`).
    pub key_required: bool,
    /// Consume the key on use (`AutoRemoveKey`).
    pub auto_remove_key: bool,

    /// Trap configuration (`TrapDetectable`, `TrapDetectDC`, ...).
    pub trap: TrapSettings,

    /// Attached conversation (`Conversation`).
    pub conversation: ResRef,

    /// `OnClosed`.
    pub on_closed: ResRef,
    /// `OnDamaged`.
    pub on_damaged: ResRef,
    /// `OnDeath`.
    pub on_death: ResRef,
    /// `OnDialog`.
    pub on_dialog: ResRef,
    /// `OnDisarm`.
    pub on_disarm: ResRef,
    /// `OnEndDialogue`.
    pub on_end_dialogue: ResRef,
    /// `OnHeartbeat`.
    pub on_heartbeat: ResRef,
    /// `OnInvDisturbed`.
    pub on_inv_disturbed: ResRef,
    /// `OnLock`.
    pub on_lock: ResRef,
    /// `OnMeleeAttacked`.
    pub on_melee_attacked: ResRef,
    /// `OnOpen`.
    pub on_open: ResRef,
    /// `OnSpellCastAt`.
    pub on_spell_cast_at: ResRef,
    /// `OnTrapTriggered`.
    pub on_trap_triggered: ResRef,
    /// `OnUnlock`.
    pub on_unlock: ResRef,
    /// `OnUsed`.
    pub on_used: ResRef,
    /// `OnUserDefined`.
    pub on_user_defined: ResRef,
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

            x: get_f32(structure, "X").unwrap_or(0.0),
            y: get_f32(structure, "Y").unwrap_or(0.0),
            z: get_f32(structure, "Z").unwrap_or(0.0),
            bearing: get_f32(structure, "Bearing").unwrap_or(0.0),

            current_hp: get_i16(structure, "CurrentHP").unwrap_or(0),
            hp: get_i16(structure, "HP").unwrap_or(0),
            hardness: get_u8(structure, "Hardness").unwrap_or(0),
            fortitude: get_u8(structure, "Fort").unwrap_or(0),
            reflex: get_u8(structure, "Ref").unwrap_or(0),
            will: get_u8(structure, "Will").unwrap_or(0),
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

            lockable: get_bool(structure, "Lockable").unwrap_or(false),
            locked: get_bool(structure, "Locked").unwrap_or(false),
            open_lock_dc: get_u8(structure, "OpenLockDC").unwrap_or(0),
            close_lock_dc: get_u8(structure, "CloseLockDC").unwrap_or(0),
            key_name: get_string(structure, "KeyName").unwrap_or_default(),
            key_required: get_bool(structure, "KeyRequired").unwrap_or(false),
            auto_remove_key: get_bool(structure, "AutoRemoveKey").unwrap_or(false),

            trap: TrapSettings::read(
                TrapDefaults::PLACEABLE,
                |label| get_bool(structure, label),
                |label| get_u8(structure, label),
            ),

            conversation: get_resref(structure, "Conversation").unwrap_or_default(),

            on_closed: get_resref(structure, "OnClosed").unwrap_or_default(),
            on_damaged: get_resref(structure, "OnDamaged").unwrap_or_default(),
            on_death: get_resref(structure, "OnDeath").unwrap_or_default(),
            on_dialog: get_resref(structure, "OnDialog").unwrap_or_default(),
            on_disarm: get_resref(structure, "OnDisarm").unwrap_or_default(),
            on_end_dialogue: get_resref(structure, "OnEndDialogue").unwrap_or_default(),
            on_heartbeat: get_resref(structure, "OnHeartbeat").unwrap_or_default(),
            on_inv_disturbed: get_resref(structure, "OnInvDisturbed").unwrap_or_default(),
            on_lock: get_resref(structure, "OnLock").unwrap_or_default(),
            on_melee_attacked: get_resref(structure, "OnMeleeAttacked").unwrap_or_default(),
            on_open: get_resref(structure, "OnOpen").unwrap_or_default(),
            on_spell_cast_at: get_resref(structure, "OnSpellCastAt").unwrap_or_default(),
            on_trap_triggered: get_resref(structure, "OnTrapTriggered").unwrap_or_default(),
            on_unlock: get_resref(structure, "OnUnlock").unwrap_or_default(),
            on_used: get_resref(structure, "OnUsed").unwrap_or_default(),
            on_user_defined: get_resref(structure, "OnUserDefined").unwrap_or_default(),
        }
    }

    /// Writes this placeable back into a `Placeable List` element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("placeable index fits i32"));

        upsert_field(&mut s, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id.get()));

        upsert_field(&mut s, "Appearance", GffValue::UInt32(self.appearance));
        upsert_field(&mut s, "Animation", GffValue::Int32(self.animation));
        upsert_field(
            &mut s,
            "LocName",
            GffValue::LocalizedString(self.loc_name.clone()),
        );
        upsert_field(
            &mut s,
            "Description",
            GffValue::LocalizedString(self.description.clone()),
        );
        self.portrait
            .write(|label, value| upsert_field(&mut s, label, value));

        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        upsert_field(&mut s, "Bearing", GffValue::Single(self.bearing));

        upsert_field(&mut s, "CurrentHP", GffValue::Int16(self.current_hp));
        upsert_field(&mut s, "HP", GffValue::Int16(self.hp));
        upsert_field(&mut s, "Hardness", GffValue::UInt8(self.hardness));
        upsert_field(&mut s, "Fort", GffValue::UInt8(self.fortitude));
        upsert_field(&mut s, "Ref", GffValue::UInt8(self.reflex));
        upsert_field(&mut s, "Will", GffValue::UInt8(self.will));
        upsert_field(&mut s, "Min1HP", GffValue::UInt8(self.min1_hp.into()));
        upsert_field(&mut s, "Plot", GffValue::UInt8(self.plot.into()));
        upsert_field(&mut s, "Static", GffValue::UInt8(self.is_static.into()));
        upsert_field(
            &mut s,
            "Commandable",
            GffValue::UInt8(self.commandable.into()),
        );
        upsert_field(&mut s, "Faction", GffValue::UInt32(self.faction));

        upsert_field(&mut s, "Useable", GffValue::UInt8(self.useable.into()));
        upsert_field(
            &mut s,
            "PartyInteract",
            GffValue::UInt8(self.party_interact.into()),
        );
        upsert_field(&mut s, "Open", GffValue::UInt8(self.open.into()));
        upsert_field(&mut s, "LightState", GffValue::UInt8(self.light_state));

        upsert_field(
            &mut s,
            "HasInventory",
            GffValue::UInt8(self.has_inventory.into()),
        );
        upsert_field(
            &mut s,
            "DieWhenEmpty",
            GffValue::UInt8(self.die_when_empty.into()),
        );
        upsert_field(
            &mut s,
            "GroundPile",
            GffValue::UInt8(self.ground_pile.into()),
        );
        upsert_field(&mut s, "BodyBag", GffValue::UInt8(self.body_bag));
        upsert_field(
            &mut s,
            "IsBodyBag",
            GffValue::UInt8(self.is_body_bag.into()),
        );
        upsert_field(
            &mut s,
            "IsBodyBagVisible",
            GffValue::UInt8(self.is_body_bag_visible.into()),
        );
        upsert_field(&mut s, "IsCorpse", GffValue::UInt8(self.is_corpse.into()));
        // Presence tracks contents: an empty container has no ItemList at all.
        if !self.items.is_empty() {
            upsert_field(
                &mut s,
                "ItemList",
                GffValue::List(
                    self.items
                        .iter()
                        .enumerate()
                        .map(|(index, item)| item.to_struct(index))
                        .collect(),
                ),
            );
        }

        upsert_field(&mut s, "Lockable", GffValue::UInt8(self.lockable.into()));
        upsert_field(&mut s, "Locked", GffValue::UInt8(self.locked.into()));
        upsert_field(&mut s, "OpenLockDC", GffValue::UInt8(self.open_lock_dc));
        upsert_field(&mut s, "CloseLockDC", GffValue::UInt8(self.close_lock_dc));
        upsert_field(&mut s, "KeyName", GffValue::String(self.key_name.clone()));
        upsert_field(
            &mut s,
            "KeyRequired",
            GffValue::UInt8(self.key_required.into()),
        );
        upsert_field(
            &mut s,
            "AutoRemoveKey",
            GffValue::UInt8(self.auto_remove_key.into()),
        );

        self.trap
            .write(|label, value| upsert_field(&mut s, label, value));

        upsert_field(&mut s, "Conversation", GffValue::ResRef(self.conversation));

        upsert_field(&mut s, "OnClosed", GffValue::ResRef(self.on_closed));
        upsert_field(&mut s, "OnDamaged", GffValue::ResRef(self.on_damaged));
        upsert_field(&mut s, "OnDeath", GffValue::ResRef(self.on_death));
        upsert_field(&mut s, "OnDialog", GffValue::ResRef(self.on_dialog));
        upsert_field(&mut s, "OnDisarm", GffValue::ResRef(self.on_disarm));
        upsert_field(
            &mut s,
            "OnEndDialogue",
            GffValue::ResRef(self.on_end_dialogue),
        );
        upsert_field(&mut s, "OnHeartbeat", GffValue::ResRef(self.on_heartbeat));
        upsert_field(
            &mut s,
            "OnInvDisturbed",
            GffValue::ResRef(self.on_inv_disturbed),
        );
        upsert_field(&mut s, "OnLock", GffValue::ResRef(self.on_lock));
        upsert_field(
            &mut s,
            "OnMeleeAttacked",
            GffValue::ResRef(self.on_melee_attacked),
        );
        upsert_field(&mut s, "OnOpen", GffValue::ResRef(self.on_open));
        upsert_field(
            &mut s,
            "OnSpellCastAt",
            GffValue::ResRef(self.on_spell_cast_at),
        );
        upsert_field(
            &mut s,
            "OnTrapTriggered",
            GffValue::ResRef(self.on_trap_triggered),
        );
        upsert_field(&mut s, "OnUnlock", GffValue::ResRef(self.on_unlock));
        upsert_field(&mut s, "OnUsed", GffValue::ResRef(self.on_used));
        upsert_field(
            &mut s,
            "OnUserDefined",
            GffValue::ResRef(self.on_user_defined),
        );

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
            x: 4.25,
            bearing: 2.5,
            current_hp: 15,
            hp: 15,
            useable: true,
            has_inventory: true,
            locked: true,
            open_lock_dc: 20,
            trap: TrapSettings {
                core: TrapCore {
                    detectable: true,
                    trap_type: 2,
                    ..TrapCore::default()
                },
                ..TrapSettings::default()
            },
            on_open: ResRef::new("k_plc_open").expect("valid resref"),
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
