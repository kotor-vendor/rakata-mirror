//! Shared typed building blocks used across multiple GFF generic wrappers.
//!
//! These types reduce drift between format modules by centralizing repeated
//! field groups (for example trap settings and common trap-related scripts).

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
    pub on_closed: String,
    /// On-damaged script (`OnDamaged`).
    pub on_damaged: String,
    /// On-death script (`OnDeath`).
    pub on_death: String,
    /// On-disarm script (`OnDisarm`).
    pub on_disarm: String,
    /// On-heartbeat script (`OnHeartbeat`).
    pub on_heartbeat: String,
    /// On-lock script (`OnLock`).
    pub on_lock: String,
    /// On-melee-attacked script (`OnMeleeAttacked`).
    pub on_melee_attacked: String,
    /// On-open script (`OnOpen`).
    pub on_open: String,
    /// On-spell-cast-at script (`OnSpellCastAt`).
    pub on_spell_cast_at: String,
    /// On-trap-triggered script (`OnTrapTriggered`).
    pub on_trap_triggered: String,
    /// On-unlock script (`OnUnlock`).
    pub on_unlock: String,
    /// On-user-defined script (`OnUserDefined`).
    pub on_user_defined: String,
    /// On-fail-to-open script (`OnFailToOpen`).
    pub on_fail_to_open: String,
}

impl CommonTrapScripts {
    /// Builds the shared script bundle from caller-provided field readers.
    pub(crate) fn read<FResRef>(mut get_resref: FResRef) -> Self
    where
        FResRef: FnMut(&str) -> Option<String>,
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
    ///
    /// Each field is cloned because `GffValue::ResRef` takes an owned `String`
    /// and `&self` cannot move the field values out.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(&str, GffValue),
    {
        upsert("OnClosed", GffValue::ResRef(self.on_closed.clone()));
        upsert("OnDamaged", GffValue::ResRef(self.on_damaged.clone()));
        upsert("OnDeath", GffValue::ResRef(self.on_death.clone()));
        upsert("OnDisarm", GffValue::ResRef(self.on_disarm.clone()));
        upsert("OnHeartbeat", GffValue::ResRef(self.on_heartbeat.clone()));
        upsert("OnLock", GffValue::ResRef(self.on_lock.clone()));
        upsert(
            "OnMeleeAttacked",
            GffValue::ResRef(self.on_melee_attacked.clone()),
        );
        upsert("OnOpen", GffValue::ResRef(self.on_open.clone()));
        upsert(
            "OnSpellCastAt",
            GffValue::ResRef(self.on_spell_cast_at.clone()),
        );
        upsert(
            "OnTrapTriggered",
            GffValue::ResRef(self.on_trap_triggered.clone()),
        );
        upsert("OnUnlock", GffValue::ResRef(self.on_unlock.clone()));
        upsert(
            "OnUserDefined",
            GffValue::ResRef(self.on_user_defined.clone()),
        );
        upsert(
            "OnFailToOpen",
            GffValue::ResRef(self.on_fail_to_open.clone()),
        );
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
