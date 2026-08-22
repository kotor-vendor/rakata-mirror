//! Shared typed building blocks used across multiple GFF generic wrappers.
//!
//! These types reduce drift between format modules by centralizing repeated
//! field groups (for example trap settings and common trap-related scripts).

use rakata_core::ResRef;
use rakata_formats::gff::GffLabel;
use rakata_formats::gff_label;
use rakata_formats::GffValue;

/// A runtime object handle, as the engine hands them out.
///
/// A newtype rather than a bare `u32` because the two are not
/// interchangeable: zero is a perfectly ordinary object id, so a plain
/// integer field cannot tell "object number zero" from "no object". Every
/// type carrying one of these had that bug, defaulting to zero and thereby
/// claiming an unplaced object referred to whichever object the engine
/// numbered first.
///
/// [`Default`] is [`Self::INVALID`], which is what makes the fix structural.
/// A type holding this can keep `#[derive(Default)]` and get the right value,
/// where a bare `u32` needs every author to remember.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(u32);

impl ObjectId {
    /// The engine-wide `OBJECT_INVALID` placeholder, carried by anything that
    /// has not been assigned a runtime id.
    ///
    /// **It never lands live.** `CSWSObject`'s base constructor checks for this
    /// value and, on a match, discards it for a freshly allocated unique id.
    /// Every object type inherits that constructor, so this holds for every
    /// `ObjectId` on the axis: the ten GIT object lists, `Ifo`'s
    /// `Mod_Area_list`, and the item entries on creatures, placeables and
    /// stores alike.
    ///
    /// The audited absent-value is still this sentinel, because the
    /// replacement is resolution and a typed view projects the file. What
    /// changes is what the value means to whoever reads it back: an
    /// `ObjectId` of `0x7F000000` says "allocate me one", not "this is my id".
    /// A save editor displaying it as an identifier is displaying a request.
    pub const INVALID: Self = Self(0x7F00_0000);

    /// Wraps a raw handle.
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    /// The raw handle, for writing back into a GFF field.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// Whether this names an actual object rather than the placeholder.
    pub const fn is_valid(self) -> bool {
        self.0 != Self::INVALID.0
    }
}

impl Default for ObjectId {
    fn default() -> Self {
        Self::INVALID
    }
}

/// The mapping lives beside the newtype rather than in a table inside the
/// derive, which is what lets a view declare an `ObjectId` field with no edit
/// anywhere else.
impl rakata_formats::schema::GffScalar for ObjectId {
    const GFF_TYPE: rakata_formats::schema::GffType = rakata_formats::schema::GffType::UInt32;

    fn from_gff_value(value: &rakata_formats::GffValue) -> Option<Self> {
        <u32 as rakata_formats::schema::GffScalar>::from_gff_value(value).map(Self)
    }

    fn to_gff_value(self) -> rakata_formats::GffValue {
        rakata_formats::GffValue::UInt32(self.0)
    }
}

impl From<u32> for ObjectId {
    fn from(raw: u32) -> Self {
        Self(raw)
    }
}

impl From<ObjectId> for u32 {
    fn from(id: ObjectId) -> Self {
        id.0
    }
}

/// Where a door or placeable sits in the area and which way it faces.
///
/// The consumer set is the four door and placeable types, blueprint-side
/// placements and saved forms alike. Every one of them reads all four labels
/// with the same zero fallback and writes all four unconditionally, so the
/// block takes no per-consumer parameter.
///
/// Encounter and geometry points carry `X`, `Y` and `Z` identically and are
/// still not consumers. A spawn point faces through `Orientation` rather than
/// `Bearing`, so what counts as three of four shared labels is a position
/// triple beside a differently-named field. Same shape that keeps triggers
/// off [`CommonTrapScripts`]: shared concept, different label. Sharing the
/// triple alone across all eight is a real extraction and a wider one than
/// this block.
///
/// What blocks it is that none of those paths has an audited absent value.
/// All twenty declarations across the six schema tables are `Unexamined`, so
/// merging would assert a sameness nobody has measured. Six of them, the
/// coordinates under `Ute.Geometry` and `Ute.SpawnPointList`, are populated
/// by no file in either corpus, which is why no further sweep can settle
/// them and reading the pages is the only thing that can.
///
/// That condition covers the four labels this block already shares. Nothing
/// moved when it was introduced, since all four consumers were already
/// reading identical zeros, but an audit giving one path a different absent
/// value now lands here rather than at four separate sites.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Placement {
    /// X position (`X`).
    pub x: f32,
    /// Y position (`Y`).
    pub y: f32,
    /// Z position (`Z`).
    pub z: f32,
    /// Facing angle in radians (`Bearing`).
    pub bearing: f32,
}

impl Placement {
    /// Builds the placement block from a caller-provided field reader.
    pub(crate) fn read<FSingle>(mut get_f32: FSingle) -> Self
    where
        FSingle: FnMut(&str) -> Option<f32>,
    {
        Self {
            x: get_f32("X").unwrap_or(0.0),
            y: get_f32("Y").unwrap_or(0.0),
            z: get_f32("Z").unwrap_or(0.0),
            bearing: get_f32("Bearing").unwrap_or(0.0),
        }
    }

    /// Writes the placement block via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(GffLabel, GffValue),
    {
        upsert(gff_label!("X"), GffValue::Single(self.x));
        upsert(gff_label!("Y"), GffValue::Single(self.y));
        upsert(gff_label!("Z"), GffValue::Single(self.z));
        upsert(gff_label!("Bearing"), GffValue::Single(self.bearing));
    }
}

/// Saving throws shared by doors and placeables, blueprint and saved alike.
///
/// All three are recorded divergences on the absent axis, and all three are
/// the mechanism-only kind: a door constructs its saving throws and carries
/// them over where a placeable stamps a literal, and both land on zero. What
/// differs is how the default arises, not what it is, so the block needs no
/// per-consumer parameter. See [`LockState`] for the same reading applied to
/// a group where two of the pairs are weaker than that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SavingThrows {
    /// Fortitude save (`Fort`).
    pub fortitude: u8,
    /// Reflex save (`Ref`).
    pub reflex: u8,
    /// Will save (`Will`).
    pub will: u8,
}

impl SavingThrows {
    /// Builds the saving-throw block from a caller-provided field reader.
    pub(crate) fn read<FU8>(mut get_u8: FU8) -> Self
    where
        FU8: FnMut(&str) -> Option<u8>,
    {
        Self {
            fortitude: get_u8("Fort").unwrap_or(0),
            reflex: get_u8("Ref").unwrap_or(0),
            will: get_u8("Will").unwrap_or(0),
        }
    }

    /// Writes the saving-throw block via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(GffLabel, GffValue),
    {
        upsert(gff_label!("Fort"), GffValue::UInt8(self.fortitude));
        upsert(gff_label!("Ref"), GffValue::UInt8(self.reflex));
        upsert(gff_label!("Will"), GffValue::UInt8(self.will));
    }
}

/// Lock state shared by doors and placeables, blueprint and saved forms alike.
///
/// `SecretDoorDC` is not here. Only the two door types read it, so it stays a
/// loose door field rather than a placeable's eighth label that never applies.
///
/// The block takes no per-consumer defaults, and that is a measured claim
/// rather than an assumption. Five of the seven are recorded divergences on
/// the absent axis: a door constructs its lock group and carries it over
/// where a placeable stamps an unconditional literal. Both sides land on the
/// same value every time, so what differs is how the default arises, not what
/// it is, and a shared read fallback is the value all four consumers were
/// already reading. Contrast `TrapDefaults`, which exists because the trap
/// fields resolve to genuinely different values per consumer. Same test,
/// opposite answer.
///
/// Two labels are weaker than that. `Lockable` and `KeyName` are `Unexamined`
/// on the door side against a populated placeable declaration, so those two
/// pairs are one opinion and one blank rather than a measured agreement. The
/// block does not assert them: it shares the fallback the door reader already
/// used, and an audit giving the door path a different value would land here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LockState {
    /// Whether the object can be locked at all (`Lockable`).
    pub lockable: bool,
    /// Whether the object is currently locked (`Locked`).
    pub locked: bool,
    /// Whether opening requires the named key (`KeyRequired`).
    pub key_required: bool,
    /// Tag of the key that opens it (`KeyName`).
    pub key_name: String,
    /// Whether the key is consumed on use (`AutoRemoveKey`).
    pub auto_remove_key: bool,
    /// Security DC to pick the lock (`OpenLockDC`).
    pub open_lock_dc: u8,
    /// Security DC to relock it (`CloseLockDC`).
    pub close_lock_dc: u8,
}

impl LockState {
    /// Builds the lock block from caller-provided field readers.
    pub(crate) fn read<FBool, FString, FU8>(
        mut get_bool: FBool,
        mut get_string: FString,
        mut get_u8: FU8,
    ) -> Self
    where
        FBool: FnMut(&str) -> Option<bool>,
        FString: FnMut(&str) -> Option<String>,
        FU8: FnMut(&str) -> Option<u8>,
    {
        Self {
            lockable: get_bool("Lockable").unwrap_or(false),
            locked: get_bool("Locked").unwrap_or(false),
            key_required: get_bool("KeyRequired").unwrap_or(false),
            key_name: get_string("KeyName").unwrap_or_default(),
            auto_remove_key: get_bool("AutoRemoveKey").unwrap_or(false),
            open_lock_dc: get_u8("OpenLockDC").unwrap_or(0),
            close_lock_dc: get_u8("CloseLockDC").unwrap_or(0),
        }
    }

    /// Writes the lock block via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(GffLabel, GffValue),
    {
        upsert(
            gff_label!("Lockable"),
            GffValue::UInt8(u8::from(self.lockable)),
        );
        upsert(gff_label!("Locked"), GffValue::UInt8(u8::from(self.locked)));
        upsert(
            gff_label!("KeyRequired"),
            GffValue::UInt8(u8::from(self.key_required)),
        );
        upsert(
            gff_label!("KeyName"),
            GffValue::String(self.key_name.clone()),
        );
        upsert(
            gff_label!("AutoRemoveKey"),
            GffValue::UInt8(u8::from(self.auto_remove_key)),
        );
        upsert(gff_label!("OpenLockDC"), GffValue::UInt8(self.open_lock_dc));
        upsert(
            gff_label!("CloseLockDC"),
            GffValue::UInt8(self.close_lock_dc),
        );
    }
}

/// The four trap fields every trap-bearing type writes.
///
/// Split out of [`TrapSettings`] because a saved trigger writes exactly these
/// and none of `TrapDetectDC`, `DisarmDC` or `TrapFlag`. Before the split it
/// could not use the shared block at all, since writing the block back would
/// have put three fields on a trigger the engine never puts there, so it
/// carried the four as loose fields with hand-written fallbacks instead. One
/// of those fallbacks read `TrapType` as `0`, a real `traps.2da` row, where
/// the sentinel is `0xFF`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrapCore {
    /// Trap-detectable flag (`TrapDetectable`).
    pub detectable: bool,
    /// Trap-disarmable flag (`TrapDisarmable`).
    pub disarmable: bool,
    /// Trap one-shot flag (`TrapOneShot`).
    pub one_shot: bool,
    /// Trap type (`TrapType`).
    pub trap_type: u8,
}

/// The full trap block: the shared core plus the three fields only doors and
/// placeables write.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrapSettings {
    /// The four fields every trap-bearing type writes.
    pub core: TrapCore,
    /// Trap detect DC (`TrapDetectDC`).
    pub detect_dc: u8,
    /// Trap disarm DC (`DisarmDC`).
    pub disarm_dc: u8,
    /// Trap flag (`TrapFlag`).
    pub flag: u8,
}

/// The `PortraitId` value that hands control back to the `Portrait` resref.
///
/// A trigger's read stamps this when the file carries no `PortraitId`, which
/// lands inside the documented `>= 0xFFFE` range where the engine consults
/// the string field instead of the id. Defaulting to `0` would name portrait
/// row zero and shadow the resref, which is the opposite behaviour.
pub const PORTRAIT_ID_USE_RESREF: u16 = 0xFFFF;

/// The inventory-grid position an item that has never been placed holds.
///
/// `Repos_PosX` and `Repos_Posy` are BYTEs read only by the nested container
/// path, and both default to `0xFF` rather than to a plain zero. Grid slot 0
/// is a real slot, so a zero fallback places every unplaced item in the
/// top-left corner.
pub const REPOS_UNPLACED: u8 = 0xFF;

/// [`REPOS_UNPLACED`] at the width the file declares.
///
/// Vanilla files carry these fields as WORD while the engine's read call takes
/// a BYTE, so the sentinel needs both widths. Written as a literal rather than
/// widened from its sibling because `Into` is not const here, and the two are
/// held together by the assertion below instead.
pub const REPOS_UNPLACED_WORD: u16 = 0xFF;

/// `SoundSetFile`'s "nothing assigned" sentinel.
///
/// The label reads like a resref and is not one: it is a `soundset.2da` row
/// index read as a WORD, and the constructor sets `-1`. Row 0 is a real
/// soundset, so a zero fallback assigns every creature the first row in the
/// table rather than leaving it unassigned.
///
/// Fourth in a family that keeps producing the same defect, alongside
/// [`PORTRAIT_ID_USE_RESREF`], [`TRAP_TYPE_ABSENT`] and the encounter's
/// object references. A "nothing assigned" sentinel in this engine is almost
/// never zero, because zero is a valid row in whatever table the field
/// indexes.
pub const SOUNDSET_UNASSIGNED: u16 = 0xFFFF;

/// `TrapType`'s value when a file does not carry one.
///
/// Not a `traps.2da` row. Row `255` does not exist in vanilla data, so a file
/// missing both this and `OnTrapTriggered` sends the engine to an
/// out-of-range lookup rather than to a clean "no trap" state. Reading an
/// absent `TrapType` as `0` instead would name a row that does exist, turning
/// "no trap configured" into "trap type 0".
pub const TRAP_TYPE_ABSENT: u8 = 0xFF;

/// What one loader holds for the trap fields a file leaves out.
///
/// Three consumers share `TrapSettings` and none of them agree. A door
/// carries its constructor's armed flags over, a placeable's read stamps `0`
/// across all three, and a trigger stamps `0` over two of them while
/// `TrapOneShot` carries `1` over like a door's. So the defaults cannot live
/// in the shared reader; they belong to whoever is calling it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TrapDefaults {
    detectable: bool,
    disarmable: bool,
    one_shot: bool,
}

impl TrapDefaults {
    /// `CSWSDoor`: the constructor arms all three and every read carries over.
    pub(crate) const DOOR: Self = Self {
        detectable: true,
        disarmable: true,
        one_shot: true,
    };

    /// `CSWSTrigger`: `TrapDetectable` and `TrapDisarmable` are constructed
    /// armed and then stamped `0` by their own reads, so a trigger that omits
    /// them loads undetectable and undisarmable. `TrapOneShot` is the one that
    /// genuinely carries its constructed `1`.
    pub(crate) const TRIGGER: Self = Self {
        detectable: false,
        disarmable: false,
        one_shot: true,
    };

    /// `CSWSPlaceable`: all three constructed armed and all three stamped `0`,
    /// so an absent trap flag set loads as a non-functional trap.
    pub(crate) const PLACEABLE: Self = Self {
        detectable: false,
        disarmable: false,
        one_shot: false,
    };
}

impl TrapCore {
    /// Builds the shared trap core from caller-provided field readers.
    ///
    /// `defaults` is the calling loader's own absent-field behaviour; see
    /// [`TrapDefaults`] for why it cannot be one shared set. `TrapType` needs
    /// no per-consumer default because every loader resolves an absent one to
    /// the same sentinel.
    pub(crate) fn read<FBool, FU8>(
        defaults: TrapDefaults,
        mut get_bool: FBool,
        mut get_u8: FU8,
    ) -> Self
    where
        FBool: FnMut(&str) -> Option<bool>,
        FU8: FnMut(&str) -> Option<u8>,
    {
        Self {
            detectable: get_bool("TrapDetectable").unwrap_or(defaults.detectable),
            disarmable: get_bool("TrapDisarmable").unwrap_or(defaults.disarmable),
            one_shot: get_bool("TrapOneShot").unwrap_or(defaults.one_shot),
            trap_type: get_u8("TrapType").unwrap_or(TRAP_TYPE_ABSENT),
        }
    }

    /// Writes the shared trap core via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(GffLabel, GffValue),
    {
        upsert(
            gff_label!("TrapDetectable"),
            GffValue::UInt8(u8::from(self.detectable)),
        );
        upsert(
            gff_label!("TrapDisarmable"),
            GffValue::UInt8(u8::from(self.disarmable)),
        );
        upsert(
            gff_label!("TrapOneShot"),
            GffValue::UInt8(u8::from(self.one_shot)),
        );
        upsert(gff_label!("TrapType"), GffValue::UInt8(self.trap_type));
    }
}

impl TrapSettings {
    /// Builds the full trap block from caller-provided field readers.
    pub(crate) fn read<FBool, FU8>(
        defaults: TrapDefaults,
        mut get_bool: FBool,
        mut get_u8: FU8,
    ) -> Self
    where
        FBool: FnMut(&str) -> Option<bool>,
        FU8: FnMut(&str) -> Option<u8>,
    {
        Self {
            core: TrapCore::read(defaults, &mut get_bool, &mut get_u8),
            detect_dc: get_u8("TrapDetectDC").unwrap_or(0),
            disarm_dc: get_u8("DisarmDC").unwrap_or(0),
            flag: get_u8("TrapFlag").unwrap_or(0),
        }
    }

    /// Writes the full trap block via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(GffLabel, GffValue),
    {
        self.core.write(&mut upsert);
        upsert(gff_label!("TrapDetectDC"), GffValue::UInt8(self.detect_dc));
        upsert(gff_label!("DisarmDC"), GffValue::UInt8(self.disarm_dc));
        upsert(gff_label!("TrapFlag"), GffValue::UInt8(self.flag));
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
}

/// The resref a script slot holds when a file does not name one.
///
/// A door's constructor pre-arms all fifteen slots with the literal string
/// `"default"`, and a trigger's does the same for its seven, so an absent hook
/// on either resolves to that name rather than to nothing. This is the
/// mechanism behind the documented `traps.2da` fallback: `OnTrapTriggered`
/// becomes `"default"` on its own, which is one of the three spellings that
/// routes to the table. A placeable's constructor arms nothing, so its hooks
/// really are empty when absent.
pub const SCRIPT_SLOT_SEED: ResRef = match ResRef::const_new("default") {
    Ok(seed) => seed,
    // Unreachable: a seven-character ASCII literal is inside every ResRef
    // limit. `expect` is not const, so the match spells out the same thing.
    Err(_) => panic!("\"default\" is a valid resref"),
};

impl CommonTrapScripts {
    /// Builds the shared script bundle from caller-provided field readers.
    ///
    /// `seed` is what the calling loader's constructor left in each slot:
    /// [`SCRIPT_SLOT_SEED`] for a door, empty for a placeable.
    pub(crate) fn read<FResRef>(seed: ResRef, mut get_resref: FResRef) -> Self
    where
        FResRef: FnMut(&str) -> Option<ResRef>,
    {
        Self {
            on_closed: get_resref("OnClosed").unwrap_or(seed),
            on_damaged: get_resref("OnDamaged").unwrap_or(seed),
            on_death: get_resref("OnDeath").unwrap_or(seed),
            on_disarm: get_resref("OnDisarm").unwrap_or(seed),
            on_heartbeat: get_resref("OnHeartbeat").unwrap_or(seed),
            on_lock: get_resref("OnLock").unwrap_or(seed),
            on_melee_attacked: get_resref("OnMeleeAttacked").unwrap_or(seed),
            on_open: get_resref("OnOpen").unwrap_or(seed),
            on_spell_cast_at: get_resref("OnSpellCastAt").unwrap_or(seed),
            on_trap_triggered: get_resref("OnTrapTriggered").unwrap_or(seed),
            on_unlock: get_resref("OnUnlock").unwrap_or(seed),
            on_user_defined: get_resref("OnUserDefined").unwrap_or(seed),
        }
    }

    /// Writes the shared script bundle via caller-provided upsert callback.
    pub(crate) fn write<FUpsert>(&self, mut upsert: FUpsert)
    where
        FUpsert: FnMut(GffLabel, GffValue),
    {
        upsert(gff_label!("OnClosed"), GffValue::ResRef(self.on_closed));
        upsert(gff_label!("OnDamaged"), GffValue::ResRef(self.on_damaged));
        upsert(gff_label!("OnDeath"), GffValue::ResRef(self.on_death));
        upsert(gff_label!("OnDisarm"), GffValue::ResRef(self.on_disarm));
        upsert(
            gff_label!("OnHeartbeat"),
            GffValue::ResRef(self.on_heartbeat),
        );
        upsert(gff_label!("OnLock"), GffValue::ResRef(self.on_lock));
        upsert(
            gff_label!("OnMeleeAttacked"),
            GffValue::ResRef(self.on_melee_attacked),
        );
        upsert(gff_label!("OnOpen"), GffValue::ResRef(self.on_open));
        upsert(
            gff_label!("OnSpellCastAt"),
            GffValue::ResRef(self.on_spell_cast_at),
        );
        upsert(
            gff_label!("OnTrapTriggered"),
            GffValue::ResRef(self.on_trap_triggered),
        );
        upsert(gff_label!("OnUnlock"), GffValue::ResRef(self.on_unlock));
        upsert(
            gff_label!("OnUserDefined"),
            GffValue::ResRef(self.on_user_defined),
        );
    }
}

/// How a saved object names its portrait.
///
/// A saved object carries either `Portrait`, a resref naming the image
/// directly, or `PortraitId`, a row index into `portraits.2da`. Across every
/// placeable and trigger in the fixture saves the two are exactly
/// complementary: never both on one object, and never neither. Modelling them
/// as one value rather than two [`Option`]s means the state where an object
/// claims both, or claims neither, cannot be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedPortrait {
    /// `Portrait`: a resref naming the portrait image.
    ResRef(ResRef),
    /// `PortraitId`: a row index into `portraits.2da`.
    Id(u16),
}

impl Default for SavedPortrait {
    /// The `PortraitId` sentinel the engine stamps when the field is absent.
    ///
    /// This was `Id(0)`, which is row 0 of `portraits.2da` and a real
    /// portrait. `utp.md` and `utt.md` both state the absent value outright:
    /// an unconditional literal `0xFFFF`, matching what `Utc` and `Utt`
    /// already read for the same label. `0xFFFF` fails the `< 0xFFFE` check,
    /// so the engine goes on to the `Portrait` resref instead of looking up a
    /// row, which is the opposite branch from the one row 0 takes.
    ///
    /// The sentinel is kept rather than resolved to the empty resref it
    /// eventually reaches. What the engine's member holds is `0xFFFF`; which
    /// branch that then selects is resolution, and a typed view projects the
    /// file rather than running the resolution.
    fn default() -> Self {
        Self::Id(PORTRAIT_ID_USE_RESREF)
    }
}

impl SavedPortrait {
    /// Reads whichever of the two fields the object carries.
    ///
    /// Prefers `Portrait` when both somehow appear, since a resref names an
    /// image outright and a row index still has to be looked up.
    pub(crate) fn read<FRes, FU16>(mut get_resref: FRes, mut get_u16: FU16) -> Self
    where
        FRes: FnMut(&str) -> Option<ResRef>,
        FU16: FnMut(&str) -> Option<u16>,
    {
        match (get_resref("Portrait"), get_u16("PortraitId")) {
            (Some(resref), _) => Self::ResRef(resref),
            (None, Some(id)) => Self::Id(id),
            (None, None) => Self::default(),
        }
    }

    /// Writes back the one field this portrait uses, and only that one.
    pub(crate) fn write<F>(&self, mut upsert: F)
    where
        F: FnMut(GffLabel, GffValue),
    {
        match self {
            Self::ResRef(resref) => upsert(gff_label!("Portrait"), GffValue::ResRef(*resref)),
            Self::Id(id) => upsert(gff_label!("PortraitId"), GffValue::UInt16(*id)),
        }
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
        use rakata_formats::gff::get_f32;
        Self {
            point_x: get_f32(s, "PointX").unwrap_or(0.0),
            point_y: get_f32(s, "PointY").unwrap_or(0.0),
            point_z: get_f32(s, "PointZ").unwrap_or(0.0),
        }
    }

    /// Converts this trigger point to a raw GFF struct.
    pub fn to_gff_struct(&self) -> rakata_formats::GffStruct {
        use rakata_formats::gff::upsert_field;
        let mut s = rakata_formats::GffStruct::new(0);
        upsert_field(&mut s, gff_label!("PointX"), GffValue::Single(self.point_x));
        upsert_field(&mut s, gff_label!("PointY"), GffValue::Single(self.point_y));
        upsert_field(&mut s, gff_label!("PointZ"), GffValue::Single(self.point_z));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The absent-both state, which the reader-defaults guard cannot reach.
    ///
    /// That guard drops one label per probe, so dropping `PortraitId` leaves
    /// `Portrait` in the file and the read takes the resref branch rather
    /// than its own fallback. A fallback that only fires when two labels are
    /// missing together needs a test that omits both.
    #[test]
    fn neither_portrait_field_present_gives_the_engine_sentinel() {
        let portrait = SavedPortrait::read(|_| None, |_| None);

        assert_eq!(portrait, SavedPortrait::Id(PORTRAIT_ID_USE_RESREF));
    }

    #[test]
    fn an_explicit_portrait_id_is_kept() {
        let portrait = SavedPortrait::read(|_| None, |_| Some(42));

        assert_eq!(portrait, SavedPortrait::Id(42));
    }
}

#[cfg(test)]
mod sentinel_tests {
    use super::{REPOS_UNPLACED, REPOS_UNPLACED_WORD};

    /// The two widths of the grid sentinel must name the same value.
    ///
    /// They are separate literals because `Into` is not const, so nothing but
    /// this keeps them from drifting apart.
    #[test]
    fn the_grid_sentinel_agrees_across_its_two_widths() {
        assert_eq!(u16::from(REPOS_UNPLACED), REPOS_UNPLACED_WORD);
    }
}
