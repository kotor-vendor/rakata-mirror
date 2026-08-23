//! Types and engine sentinels more than one view needs.
//!
//! Shared *types*, not shared *schemas*. A field block that several views
//! declare is a claim that every axis matches at every path, which is a
//! measurement, and it belongs beside the views that made it: GIT's live in
//! [`git::blocks`](crate::git::blocks). What is left here has no per-owner
//! facts to diverge. [`ObjectId`] is a newtype over a handle the engine hands
//! out, identical wherever it appears, and the constants are single values the
//! engine itself uses as sentinels.
//!
//! The distinction is the finding rather than a tidy-up. Of the sharing
//! candidates GIT raised, most were refused because some copy differed on an
//! axis. `ObjectId` never wobbled.

use rakata_core::ResRef;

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
