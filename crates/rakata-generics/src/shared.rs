//! Shared typed building blocks used across multiple GFF generic wrappers.
//!
//! These types reduce drift between format modules by centralizing repeated
//! field groups (for example trap settings and common trap-related scripts).

use rakata_core::ResRef;
use rakata_formats::GffValue;

/// Shared trap configuration block used by door/placeable/trap-like templates.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrapSettings {
    /// Trap-detectable flag (`TrapDetectable`).
    pub detectable: bool,
    /// Trap detect DC (`TrapDetectDC`).
    pub detect_dc: u8,
    /// Trap-disarmable flag (`TrapDisarmable`).
    pub disarmable: bool,
    /// Trap disarm DC (`DisarmDC`).
    pub disarm_dc: u8,
    /// Trap flag (`TrapFlag`).
    pub flag: u8,
    /// Trap one-shot flag (`TrapOneShot`).
    pub one_shot: bool,
    /// Trap type (`TrapType`).
    pub trap_type: u8,
}

impl TrapSettings {
    /// Builds trap settings from caller-provided field readers.
    pub(crate) fn read<FBool, FU8>(mut get_bool: FBool, mut get_u8: FU8) -> Self
    where
        FBool: FnMut(&str) -> Option<bool>,
        FU8: FnMut(&str) -> Option<u8>,
    {
        Self {
            detectable: get_bool("TrapDetectable").unwrap_or(false),
            detect_dc: get_u8("TrapDetectDC").unwrap_or(0),
            disarmable: get_bool("TrapDisarmable").unwrap_or(false),
            disarm_dc: get_u8("DisarmDC").unwrap_or(0),
            flag: get_u8("TrapFlag").unwrap_or(0),
            one_shot: get_bool("TrapOneShot").unwrap_or(false),
            trap_type: get_u8("TrapType").unwrap_or(0),
        }
    }

    /// Writes trap settings via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(&str, GffValue),
    {
        upsert("TrapDetectable", GffValue::UInt8(u8::from(self.detectable)));
        upsert("TrapDetectDC", GffValue::UInt8(self.detect_dc));
        upsert("TrapDisarmable", GffValue::UInt8(u8::from(self.disarmable)));
        upsert("DisarmDC", GffValue::UInt8(self.disarm_dc));
        upsert("TrapFlag", GffValue::UInt8(self.flag));
        upsert("TrapOneShot", GffValue::UInt8(u8::from(self.one_shot)));
        upsert("TrapType", GffValue::UInt8(self.trap_type));
    }
}

/// Shared script hook bundle common to placeables and doors.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommonTrapScripts {
    /// On-closed script (`OnClosed`).
    pub on_closed: ResRef,
    /// On-damaged script (`OnDamaged`).
    pub on_damaged: ResRef,
    /// On-death script (`OnDeath`).
    pub on_death: ResRef,
    /// On-disarm script (`OnDisarm`).
    pub on_disarm: ResRef,
    /// On-heartbeat script (`OnHeartbeat`).
    pub on_heartbeat: ResRef,
    /// On-lock script (`OnLock`).
    pub on_lock: ResRef,
    /// On-melee-attacked script (`OnMeleeAttacked`).
    pub on_melee_attacked: ResRef,
    /// On-open script (`OnOpen`).
    pub on_open: ResRef,
    /// On-spell-cast-at script (`OnSpellCastAt`).
    pub on_spell_cast_at: ResRef,
    /// On-trap-triggered script (`OnTrapTriggered`).
    pub on_trap_triggered: ResRef,
    /// On-unlock script (`OnUnlock`).
    pub on_unlock: ResRef,
    /// On-user-defined script (`OnUserDefined`).
    pub on_user_defined: ResRef,
    /// On-fail-to-open script (`OnFailToOpen`).
    pub on_fail_to_open: ResRef,
}

impl CommonTrapScripts {
    /// Builds the shared script bundle from caller-provided field readers.
    pub(crate) fn read<FResRef>(mut get_resref: FResRef) -> Self
    where
        FResRef: FnMut(&str) -> Option<ResRef>,
    {
        Self {
            on_closed: get_resref("OnClosed").unwrap_or_default(),
            on_damaged: get_resref("OnDamaged").unwrap_or_default(),
            on_death: get_resref("OnDeath").unwrap_or_default(),
            on_disarm: get_resref("OnDisarm").unwrap_or_default(),
            on_heartbeat: get_resref("OnHeartbeat").unwrap_or_default(),
            on_lock: get_resref("OnLock").unwrap_or_default(),
            on_melee_attacked: get_resref("OnMeleeAttacked").unwrap_or_default(),
            on_open: get_resref("OnOpen").unwrap_or_default(),
            on_spell_cast_at: get_resref("OnSpellCastAt").unwrap_or_default(),
            on_trap_triggered: get_resref("OnTrapTriggered").unwrap_or_default(),
            on_unlock: get_resref("OnUnlock").unwrap_or_default(),
            on_user_defined: get_resref("OnUserDefined").unwrap_or_default(),
            on_fail_to_open: get_resref("OnFailToOpen").unwrap_or_default(),
        }
    }

    /// Writes the shared script bundle via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(&str, GffValue),
    {
        upsert("OnClosed", GffValue::ResRef(self.on_closed));
        upsert("OnDamaged", GffValue::ResRef(self.on_damaged));
        upsert("OnDeath", GffValue::ResRef(self.on_death));
        upsert("OnDisarm", GffValue::ResRef(self.on_disarm));
        upsert("OnHeartbeat", GffValue::ResRef(self.on_heartbeat));
        upsert("OnLock", GffValue::ResRef(self.on_lock));
        upsert("OnMeleeAttacked", GffValue::ResRef(self.on_melee_attacked));
        upsert("OnOpen", GffValue::ResRef(self.on_open));
        upsert("OnSpellCastAt", GffValue::ResRef(self.on_spell_cast_at));
        upsert("OnTrapTriggered", GffValue::ResRef(self.on_trap_triggered));
        upsert("OnUnlock", GffValue::ResRef(self.on_unlock));
        upsert("OnUserDefined", GffValue::ResRef(self.on_user_defined));
        upsert("OnFailToOpen", GffValue::ResRef(self.on_fail_to_open));
    }
}

/// Shared grid/repository position used by inventory list entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InventoryGridPosition {
    /// Repository/grid X coordinate.
    pub x: u16,
    /// Repository/grid Y coordinate.
    pub y: u16,
}

/// A vertex in a trigger geometry polygon (`PointX`/`PointY`/`PointZ`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitTriggerPoint {
    /// X coordinate (`PointX`).
    pub point_x: f32,
    /// Y coordinate (`PointY`).
    pub point_y: f32,
    /// Z coordinate (`PointZ`).
    pub point_z: f32,
}

impl GitTriggerPoint {
    /// Builds a trigger point from a raw GFF struct.
    pub fn from_gff_struct(s: &rakata_formats::GffStruct) -> Self {
        use crate::gff_helpers::get_f32;
        Self {
            point_x: get_f32(s, "PointX").unwrap_or(0.0),
            point_y: get_f32(s, "PointY").unwrap_or(0.0),
            point_z: get_f32(s, "PointZ").unwrap_or(0.0),
        }
    }

    /// Converts this trigger point to a raw GFF struct.
    pub fn to_gff_struct(&self) -> rakata_formats::GffStruct {
        use crate::gff_helpers::upsert_field;
        let mut s = rakata_formats::GffStruct::new(0);
        upsert_field(&mut s, "PointX", GffValue::Single(self.point_x));
        upsert_field(&mut s, "PointY", GffValue::Single(self.point_y));
        upsert_field(&mut s, "PointZ", GffValue::Single(self.point_z));
        s
    }
}
