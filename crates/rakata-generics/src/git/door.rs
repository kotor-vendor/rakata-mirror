//! Door placements in a GIT.

use rakata_core::{ResRef, StrRef};
use rakata_formats::{
    gff_schema::{AbsentDefault, DefaultValue, FieldLife, FieldSchema, GffType},
    GffLocalizedString, GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::gff_helpers::{
    get_bool, get_f32, get_i16, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use crate::shared::{
    ObjectId, SavedPortrait, TrapDefaults, TrapSettings, PORTRAIT_ID_USE_RESREF, SCRIPT_SLOT_SEED,
};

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
/// Every door placement in a real install carries a `Tag`, with a real value,
/// and the engine does not read it. A templated door takes its tag from the
/// `.utd` blueprint, and there is no overlay: the placement's copy has no way
/// to win. Same label and same concept as the blueprint's live one, which is
/// exactly why it needs saying. A field being read somewhere is not evidence
/// about this copy.
///
/// That makes it a modder trap rather than a harmless leftover. Set it on a
/// placement expecting that door to answer to the new tag and nothing
/// happens, silently. It belongs in a Phase 1 rule on the raw tree, which is
/// where a dead field can be reported instead of quietly dropped.
///
/// A consequence worth its own rule: two placements sharing a blueprint get
/// the same tag, so a tag-based script reference to either breaks. Vanilla
/// gives every door its own blueprint and never trips it. Filed as #46.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitDoor {
    /// Template resref (`TemplateResRef`), resolved against a `.utd`.
    pub template_resref: ResRef,
    /// Facing angle in radians (`Bearing`).
    pub bearing: f32,
    /// X position (`X`).
    pub x: f32,
    /// Y position (`Y`).
    pub y: f32,
    /// Z position (`Z`).
    pub z: f32,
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
            bearing: get_f32(s, "Bearing").unwrap_or(0.0),
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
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
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "Bearing", GffValue::Single(self.bearing));
        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        upsert_field(
            &mut s,
            "LinkedToModule",
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(&mut s, "LinkedTo", GffValue::String(self.linked_to.clone()));
        upsert_field(
            &mut s,
            "LinkedToFlags",
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut s,
            "TransitionDestin",
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
        upsert_field(&mut s, "Appearance", GffValue::UInt32(self.appearance));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id.get()));
        s
    }
}

/// GIT `Door List` entry child schema (struct type 8).
pub(crate) static DOOR_LIST_CHILDREN: &[FieldSchema] = &[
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
    // Legitimate content in every vanilla door placement, and read by
    // nothing: the tag comes from the `.utd` blueprint with no overlay.
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "a templated placement takes its tag from the blueprint, which the placement cannot override",
        ),
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::NotAConstant("utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::NotAConstant("utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::NotAConstant("utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TransitionDestin",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, "utt.md: TransitionDestin reads unconditionally regardless of source struct and carries over the object's own current value, an empty localized string from construction"),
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
        label: "AutoRemoveKey",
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
        label: "DisarmDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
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
        label: "GenericType",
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
        label: "LoadScreenID",
        expected_type: GffType::UInt16,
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
        label: "OnClick",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnClosed",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDamaged",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDeath",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDialog",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnDisarm",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnFailToOpen",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnLock",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnMeleeAttacked",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnOpen",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnSpellCastAt",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnTrapTriggered",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnUnlock",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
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
        label: "OpenState",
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
        absent: AbsentDefault::Unexamined,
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
            "utd.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same as \
UTC/UTT/UTP; there is a single read site for doors, so this is the one and only default",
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
        label: "SecretDoorDC",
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
        label: "TrapDetectDC",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapDetectable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapDisarmable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapFlag",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapOneShot",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TrapType",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), "utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does"),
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

// Doors as stored inside a save game.
//
// A static `.git` door is a placement: a `TemplateResRef` plus a position,
// and the engine loads the `.utd` behind it. A savegame door carries the
// whole object inline, so the fields here are the ones a `.utd` would have
// supplied plus the runtime state the blueprint has no place for.
//
// ## Position is spelled differently here than on a creature
//
// Doors and placeables use bare `X` / `Y` / `Z` with a single `Bearing`
// scalar for facing. Creatures, triggers, stores and waypoints use
// `XPosition` and a three-component orientation. The engine is not
// consistent about this, so each saved type carries its own spellings rather
// than sharing a position block that would have to be told which dialect to
// write.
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

    /// Open / closed / destroyed state (`OpenState`).
    pub open_state: u8,
    /// Can be locked at all (`Lockable`).
    pub lockable: bool,
    /// Currently locked (`Locked`).
    pub locked: bool,
    /// DC to pick the lock (`OpenLockDC`).
    pub open_lock_dc: u8,
    /// DC to re-lock (`CloseLockDC`).
    pub close_lock_dc: u8,
    /// DC to spot a secret door (`SecretDoorDC`).
    pub secret_door_dc: u8,
    /// Key tag that opens this door (`KeyName`).
    pub key_name: String,
    /// A key is required regardless of lock DC (`KeyRequired`).
    pub key_required: bool,
    /// Consume the key on use (`AutoRemoveKey`).
    pub auto_remove_key: bool,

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

    /// `OnClick`.
    pub on_click: ResRef,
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
    /// `OnFailToOpen`.
    pub on_fail_to_open: ResRef,
    /// `OnHeartbeat`.
    pub on_heartbeat: ResRef,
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
    /// `OnUserDefined`.
    pub on_user_defined: ResRef,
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

            open_state: get_u8(structure, "OpenState").unwrap_or(0),
            lockable: get_bool(structure, "Lockable").unwrap_or(false),
            locked: get_bool(structure, "Locked").unwrap_or(false),
            open_lock_dc: get_u8(structure, "OpenLockDC").unwrap_or(0),
            close_lock_dc: get_u8(structure, "CloseLockDC").unwrap_or(0),
            secret_door_dc: get_u8(structure, "SecretDoorDC").unwrap_or(0),
            key_name: get_string(structure, "KeyName").unwrap_or_default(),
            key_required: get_bool(structure, "KeyRequired").unwrap_or(false),
            auto_remove_key: get_bool(structure, "AutoRemoveKey").unwrap_or(false),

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
            on_click: get_resref(structure, "OnClick").unwrap_or(SCRIPT_SLOT_SEED),
            on_closed: get_resref(structure, "OnClosed").unwrap_or(SCRIPT_SLOT_SEED),
            on_damaged: get_resref(structure, "OnDamaged").unwrap_or(SCRIPT_SLOT_SEED),
            on_death: get_resref(structure, "OnDeath").unwrap_or(SCRIPT_SLOT_SEED),
            on_dialog: get_resref(structure, "OnDialog").unwrap_or(SCRIPT_SLOT_SEED),
            on_disarm: get_resref(structure, "OnDisarm").unwrap_or(SCRIPT_SLOT_SEED),
            on_fail_to_open: get_resref(structure, "OnFailToOpen").unwrap_or(SCRIPT_SLOT_SEED),
            on_heartbeat: get_resref(structure, "OnHeartbeat").unwrap_or(SCRIPT_SLOT_SEED),
            on_lock: get_resref(structure, "OnLock").unwrap_or(SCRIPT_SLOT_SEED),
            on_melee_attacked: get_resref(structure, "OnMeleeAttacked").unwrap_or(SCRIPT_SLOT_SEED),
            on_open: get_resref(structure, "OnOpen").unwrap_or(SCRIPT_SLOT_SEED),
            on_spell_cast_at: get_resref(structure, "OnSpellCastAt").unwrap_or(SCRIPT_SLOT_SEED),
            on_trap_triggered: get_resref(structure, "OnTrapTriggered").unwrap_or(SCRIPT_SLOT_SEED),
            on_unlock: get_resref(structure, "OnUnlock").unwrap_or(SCRIPT_SLOT_SEED),
            on_user_defined: get_resref(structure, "OnUserDefined").unwrap_or(SCRIPT_SLOT_SEED),
        }
    }

    /// Writes this door back into a `Door List` element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("door index fits i32"));

        upsert_field(&mut s, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id.get()));

        upsert_field(&mut s, "Appearance", GffValue::UInt32(self.appearance));
        upsert_field(&mut s, "GenericType", GffValue::UInt8(self.generic_type));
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

        upsert_field(&mut s, "OpenState", GffValue::UInt8(self.open_state));
        upsert_field(&mut s, "Lockable", GffValue::UInt8(self.lockable.into()));
        upsert_field(&mut s, "Locked", GffValue::UInt8(self.locked.into()));
        upsert_field(&mut s, "OpenLockDC", GffValue::UInt8(self.open_lock_dc));
        upsert_field(&mut s, "CloseLockDC", GffValue::UInt8(self.close_lock_dc));
        upsert_field(&mut s, "SecretDoorDC", GffValue::UInt8(self.secret_door_dc));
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

        upsert_field(&mut s, "LinkedTo", GffValue::String(self.linked_to.clone()));
        upsert_field(
            &mut s,
            "LinkedToFlags",
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut s,
            "LinkedToModule",
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut s,
            "TransitionDestin",
            GffValue::LocalizedString(self.transition_destin.clone()),
        );
        upsert_field(
            &mut s,
            "LoadScreenID",
            GffValue::UInt16(self.load_screen_id),
        );

        upsert_field(&mut s, "Conversation", GffValue::ResRef(self.conversation));

        upsert_field(&mut s, "OnClick", GffValue::ResRef(self.on_click));
        upsert_field(&mut s, "OnClosed", GffValue::ResRef(self.on_closed));
        upsert_field(&mut s, "OnDamaged", GffValue::ResRef(self.on_damaged));
        upsert_field(&mut s, "OnDeath", GffValue::ResRef(self.on_death));
        upsert_field(&mut s, "OnDialog", GffValue::ResRef(self.on_dialog));
        upsert_field(&mut s, "OnDisarm", GffValue::ResRef(self.on_disarm));
        upsert_field(
            &mut s,
            "OnFailToOpen",
            GffValue::ResRef(self.on_fail_to_open),
        );
        upsert_field(&mut s, "OnHeartbeat", GffValue::ResRef(self.on_heartbeat));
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

    fn sample() -> SavedDoor {
        SavedDoor {
            tag: "sec_door_01".to_string(),
            object_id: ObjectId::new(0x8000_0031),
            appearance: 12,
            generic_type: 3,
            portrait: SavedPortrait::Id(42),
            x: 12.5,
            y: -3.0,
            bearing: 1.57,
            current_hp: 40,
            hp: 60,
            locked: true,
            open_lock_dc: 25,
            key_name: "sec_key".to_string(),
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
            on_open: ResRef::new("k_door_open").expect("valid resref"),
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
