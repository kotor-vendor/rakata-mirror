//! `GLOBALVARS.res` (`GVT `), the campaign's plot state.
//!
//! ## The macro emits the schema here and nothing else
//!
//! Every other view in this crate has the reader and writer generated from
//! the declarations. This one has neither, and that is the file's fault
//! rather than the macro's: a global's value is not a field. Three of the
//! four types store their values in a `VOID` blob, positionally, and the
//! model pairs each value with the catalogue name that selects it. So there
//! is no label whose reader is `get_<width>` and no label whose writer is one
//! `upsert_field`.
//!
//! What the macro still buys is the schema entries with their citations, the
//! catalogue and string-value element types, and `Default`.
//!
//! ## Layouts
//!
//! Boolean values are bit-packed one to a bit, most significant first, so
//! boolean `i` is bit `7 - (i & 7)` of byte `i >> 3` and the block runs
//! `(count >> 3) + 1` bytes. Numbers are one unsigned byte each. Locations
//! are a fixed 2400-byte array of 100 slots of 24 bytes each, written whole
//! whether or not the slots are used.
//! Strings are an ordinary GFF list.
//!
//! ## An absent value block takes the catalogue with it
//!
//! The engine reads the `Val*` block first and gates the whole walk on it, so
//! an absent block means the matching catalogue is never consulted at all and
//! that type contributes no globals. Reading the catalogue anyway would
//! invent a set of globals the engine would not have.
//!
//! An entry whose `Name` is empty is ordinary rather than corrupt: the engine
//! skips registration and never surfaces whatever sat in the matching value
//! slot. The model keeps the entry so the file round-trips, since dropping it
//! would shift every later value.
//!
//! Field-by-field absent-value findings are on
//! `docs/src/formats/save/globalvars.md` under "Absent-value behaviour".
//!
//! ## Editing a global is the one case that does not go through the document
//!
//! Everywhere else in this project an edit is `document.set(address, value)`,
//! and the change map keyed by that address is what a review surface reads.
//! **A global has no address.** Its identity is a position inside a `VOID`
//! blob, so there is no path naming one, nothing for a change map to key on,
//! and nothing a per-field revert could attach to. Setting one through the
//! document means replacing a whole value block, and the change that records
//! is `ValBoolean` going from one blob to another.
//!
//! So the shape here is deliberately different, and it is the exception rather
//! than a second way of doing things:
//!
//! - The typed view is the editing surface. `GlobalVars::set` changes one
//!   slot, and `GlobalVars::to_gff` re-encodes the file.
//! - The write-back is one whole-block set through the document, so the file
//!   still travels the one write path and a commit still sees it.
//! - A review surface decodes both sides rather than reading a path.
//!   `GlobalVars::differences` turns two readings into the named globals that
//!   actually changed, which is what a user can audit. The rows are derived
//!   from before and after every time they are shown; nothing records them,
//!   because a second record of what changed is the thing the change map
//!   exists to avoid.
//!
//! This applies to booleans, numbers and locations. `ValString` is an ordinary
//! GFF list and its elements do have addresses, but it goes the same way as
//! its three neighbours: one file, one editing surface.

use rakata_formats::gff::GffLabel;
use rakata_formats::gff::{get_binary, upsert_field};
use rakata_formats::gff_label;
use rakata_formats::{GffModel, GffStruct, GffValue};

/// Boolean identifiers the engine will register before it starts dropping
/// them with a "won't fit" log.
const BOOLEAN_CAP: usize = 900;

/// Number identifiers the engine will register.
const NUMBER_CAP: usize = 500;

/// Location identifiers the engine will register, and the slot count the
/// value block is sized for.
const LOCATION_SLOTS: usize = 100;

/// String identifiers the engine will register.
const STRING_CAP: usize = 5;

/// Floats per location slot: a position vector then an orientation vector.
const LOCATION_COMPONENTS: usize = 6;

/// Bytes per location slot.
const LOCATION_SLOT_BYTES: usize = LOCATION_COMPONENTS * 4;

/// The location block's fixed size, written whole however few slots are used.
const LOCATION_BLOCK_BYTES: usize = LOCATION_SLOTS * LOCATION_SLOT_BYTES;

/// One `Cat*` element, naming a global.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct GvtCatalogueEntry {
    /// `Name`, the identifier scripts use.
    #[gff(Name, live, stamped)]
    pub name: String,
}

/// One `ValString` element, holding a string global's text.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct GvtStringValue {
    /// `String`.
    #[gff(String, live, stamped)]
    pub value: String,
}

/// A `CScriptLocation`: a point and a facing, with no area reference in K1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScriptLocation {
    /// The stored point, `X`, `Y`, `Z`.
    pub position: [f32; 3],
    /// The stored facing, `X`, `Y`, `Z`.
    pub orientation: [f32; 3],
}

impl ScriptLocation {
    /// Reads a slot, treating anything the block does not reach as zero.
    fn from_slot(block: &[u8], slot: usize) -> Self {
        let start = slot * LOCATION_SLOT_BYTES;
        let component = |index: usize| -> f32 {
            let at = start + index * 4;
            block
                .get(at..at + 4)
                .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
                .map_or(0.0, f32::from_le_bytes)
        };
        Self {
            position: [component(0), component(1), component(2)],
            orientation: [component(3), component(4), component(5)],
        }
    }

    /// Writes a slot in place.
    ///
    /// # Panics
    ///
    /// Panics where `block` is shorter than the slot, which the callers
    /// prevent by sizing it at [`LOCATION_BLOCK_BYTES`] and capping the slot
    /// index at [`LOCATION_SLOTS`].
    fn write_slot(&self, block: &mut [u8], slot: usize) {
        let start = slot * LOCATION_SLOT_BYTES;
        for (index, component) in self
            .position
            .iter()
            .chain(self.orientation.iter())
            .enumerate()
        {
            let at = start + index * 4;
            block[at..at + 4].copy_from_slice(&component.to_le_bytes());
        }
    }
}

/// A boolean global: a plot switch or a one-shot guard.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BooleanGlobal {
    /// The catalogue name scripts address it by.
    pub name: String,
    /// The bit its slot holds.
    pub value: bool,
}

/// A number global: a small counter or a quest stage.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumberGlobal {
    /// The catalogue name scripts address it by.
    pub name: String,
    /// The byte its slot holds. A byte, so it cannot hold an arbitrary count.
    pub value: u8,
}

/// A location global: a remembered spot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LocationGlobal {
    /// The catalogue name scripts address it by.
    pub name: String,
    /// The slot's point and facing.
    pub value: ScriptLocation,
}

/// A string global: one of the handful of named text tokens.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StringGlobal {
    /// The catalogue name scripts address it by.
    pub name: String,
    /// The text the matching `ValString` element holds.
    pub value: String,
}

/// The packed payload the three VOID value blocks carry, named so the entries
/// can reach its GFF mapping.
type GvtValueBytes = Vec<u8>;

/// A save's campaign plot state.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(ValBoolean, wire = GvtValueBytes, live, not_a_constant)]
#[gff_entry(ValNumber, wire = GvtValueBytes, live, not_a_constant)]
#[gff_entry(ValLocation, wire = GvtValueBytes, live, not_a_constant)]
#[gff_entry(ValString, list = GvtStringValue, element_id = positional, live, not_a_constant)]
pub struct GlobalVars {
    /// `CatBoolean`, paired with the contents of `ValBoolean`.
    ///
    /// The codec is hand-written: a global's value is not a field, it is a
    /// position in `ValBoolean`, so nothing here is one `get_*` call.
    #[gff(CatBoolean, live, not_a_constant, list = GvtCatalogueEntry, element_id = positional, manual_read, manual_write)]
    pub booleans: Vec<BooleanGlobal>,
    /// `CatNumber`, paired with the contents of `ValNumber`.
    ///
    /// The codec is hand-written: a global's value is not a field, it is a
    /// position in `ValNumber`, so nothing here is one `get_*` call.
    #[gff(CatNumber, live, not_a_constant, list = GvtCatalogueEntry, element_id = positional, manual_read, manual_write)]
    pub numbers: Vec<NumberGlobal>,
    /// `CatLocation`, paired with the contents of `ValLocation`.
    ///
    /// The codec is hand-written: a global's value is not a field, it is a
    /// position in `ValLocation`, so nothing here is one `get_*` call.
    #[gff(CatLocation, live, not_a_constant, list = GvtCatalogueEntry, element_id = positional, manual_read, manual_write)]
    pub locations: Vec<LocationGlobal>,
    /// `CatString`, paired with the contents of `ValString`.
    ///
    /// The codec is hand-written: a global's value is not a field, it is a
    /// position in `ValString`, so nothing here is one `get_*` call.
    #[gff(CatString, live, not_a_constant, list = GvtCatalogueEntry, element_id = positional, manual_read, manual_write)]
    pub strings: Vec<StringGlobal>,
}

/// Reads a catalogue's names, dropping any past the type's cap the way the
/// engine's registration does.
fn catalogue(root: &GffStruct, label: &str, cap: usize) -> Vec<String> {
    match root.field(label) {
        Some(GffValue::List(entries)) => entries
            .iter()
            .take(cap)
            .map(|entry| GvtCatalogueEntry::read_declared(entry).name)
            .collect(),
        _ => Vec::new(),
    }
}

/// Writes a catalogue from the names of a paired list.
fn write_catalogue<'a, T>(
    root: &mut GffStruct,
    label: GffLabel,
    globals: &'a [T],
    cap: usize,
    name_of: fn(&'a T) -> &'a str,
) {
    let entries = globals
        .iter()
        .take(cap)
        .map(|global| {
            let mut element = GffStruct::new(0);
            GvtCatalogueEntry {
                name: name_of(global).to_owned(),
            }
            .write_declared(&mut element);
            element
        })
        .collect();
    upsert_field(root, label, GffValue::List(entries));
}

/// Whether the bit for `index` is set, most significant bit first.
fn bit_at(block: &[u8], index: usize) -> bool {
    block
        .get(index >> 3)
        .is_some_and(|byte| byte & (1u8 << (7 - (index & 7))) != 0)
}

/// Which catalogue a name belongs to.
///
/// The four are separate namespaces. The engine registers each from its own
/// catalogue and nothing stops one name appearing in two, so every lookup here
/// says which it means rather than searching all four and taking the first.
///
/// Ordered so a caller can sort by it. The order is the declaration's and
/// carries no meaning beyond being stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlobalKind {
    /// `CatBoolean`, a plot flag.
    Boolean,
    /// `CatNumber`, a small counter or stage.
    Number,
    /// `CatLocation`, a remembered spot.
    Location,
    /// `CatString`, a named text token.
    String,
}

/// One global's value, whichever kind it is.
#[derive(Debug, Clone, PartialEq)]
pub enum GlobalValue {
    /// A plot flag.
    Boolean(bool),
    /// A counter, which the file stores as one byte.
    Number(u8),
    /// A point and a facing.
    Location(ScriptLocation),
    /// A text token.
    String(String),
}

impl GlobalValue {
    /// Which catalogue a value of this shape belongs in.
    pub const fn kind(&self) -> GlobalKind {
        match self {
            Self::Boolean(_) => GlobalKind::Boolean,
            Self::Number(_) => GlobalKind::Number,
            Self::Location(_) => GlobalKind::Location,
            Self::String(_) => GlobalKind::String,
        }
    }
}

impl std::fmt::Display for GlobalValue {
    /// How a person reads it, since these end up in a review row.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Boolean(value) => write!(f, "{value}"),
            Self::Number(value) => write!(f, "{value}"),
            Self::String(value) => write!(f, "\"{value}\""),
            Self::Location(value) => {
                let [x, y, z] = value.position;
                write!(f, "({x}, {y}, {z})")
            }
        }
    }
}

/// A slot that could not be written.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GlobalSlotError {
    /// No global of that kind carries that name.
    ///
    /// Refused rather than appended. A global's slot is its position, so
    /// adding a name would shift every value after it, and the engine only
    /// registers what its own catalogue already lists.
    #[error("no {kind:?} global is named `{name}`")]
    NoSuchName {
        /// The catalogue that was searched.
        kind: GlobalKind,
        /// The name that was not in it.
        name: String,
    },
    /// The value is not the shape that catalogue holds.
    #[error("a {kind:?} global cannot hold {value}")]
    WrongShape {
        /// The catalogue that was addressed.
        kind: GlobalKind,
        /// What was offered.
        value: GlobalValue,
    },
}

/// One global that differs between two readings of the file.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalDifference {
    /// Which catalogue it belongs to.
    pub kind: GlobalKind,
    /// The name scripts address it by.
    pub name: String,
    /// What the earlier reading held, or `None` when it did not have it.
    pub before: Option<GlobalValue>,
    /// What the later reading holds, or `None` when it no longer does.
    pub after: Option<GlobalValue>,
}

impl GlobalVars {
    /// One global's value, by catalogue and name.
    ///
    /// `None` when that catalogue lists no such name, which is how a save that
    /// predates a mod's globals reads rather than an error.
    pub fn value(&self, kind: GlobalKind, name: &str) -> Option<GlobalValue> {
        match kind {
            GlobalKind::Boolean => self
                .booleans
                .iter()
                .find(|global| global.name == name)
                .map(|global| GlobalValue::Boolean(global.value)),
            GlobalKind::Number => self
                .numbers
                .iter()
                .find(|global| global.name == name)
                .map(|global| GlobalValue::Number(global.value)),
            GlobalKind::Location => self
                .locations
                .iter()
                .find(|global| global.name == name)
                .map(|global| GlobalValue::Location(global.value)),
            GlobalKind::String => self
                .strings
                .iter()
                .find(|global| global.name == name)
                .map(|global| GlobalValue::String(global.value.clone())),
        }
    }

    /// Changes one global's value in place.
    ///
    /// The editing surface for this file, for the reason the module docs give:
    /// a global has no address, so there is no `set` on a document that could
    /// reach one.
    ///
    /// # Errors
    ///
    /// [`GlobalSlotError::NoSuchName`] when the catalogue does not list it, and
    /// [`GlobalSlotError::WrongShape`] when the value is not what that
    /// catalogue holds.
    pub fn set(
        &mut self,
        kind: GlobalKind,
        name: &str,
        value: GlobalValue,
    ) -> Result<(), GlobalSlotError> {
        if value.kind() != kind {
            return Err(GlobalSlotError::WrongShape { kind, value });
        }
        let missing = || GlobalSlotError::NoSuchName {
            kind,
            name: name.to_owned(),
        };
        match value {
            GlobalValue::Boolean(new) => {
                self.booleans
                    .iter_mut()
                    .find(|global| global.name == name)
                    .ok_or_else(missing)?
                    .value = new;
            }
            GlobalValue::Number(new) => {
                self.numbers
                    .iter_mut()
                    .find(|global| global.name == name)
                    .ok_or_else(missing)?
                    .value = new;
            }
            GlobalValue::Location(new) => {
                self.locations
                    .iter_mut()
                    .find(|global| global.name == name)
                    .ok_or_else(missing)?
                    .value = new;
            }
            GlobalValue::String(new) => {
                self.strings
                    .iter_mut()
                    .find(|global| global.name == name)
                    .ok_or_else(missing)?
                    .value = new;
            }
        }
        Ok(())
    }

    /// Every name this file carries, with the catalogue it is in.
    pub fn names(&self) -> impl Iterator<Item = (GlobalKind, &str)> {
        let booleans = self
            .booleans
            .iter()
            .map(|global| (GlobalKind::Boolean, global.name.as_str()));
        let numbers = self
            .numbers
            .iter()
            .map(|global| (GlobalKind::Number, global.name.as_str()));
        let locations = self
            .locations
            .iter()
            .map(|global| (GlobalKind::Location, global.name.as_str()));
        let strings = self
            .strings
            .iter()
            .map(|global| (GlobalKind::String, global.name.as_str()));
        booleans.chain(numbers).chain(locations).chain(strings)
    }

    /// The globals whose value differs between two readings of this file.
    ///
    /// What a review surface shows instead of "a blob changed". Derived from
    /// the two readings every time it is asked for, so it cannot drift from
    /// them the way a recorded list would.
    ///
    /// A name in one reading and not the other is reported with `None` on that
    /// side rather than skipped. That only happens when the catalogue itself
    /// changed, which is a bigger thing than a value moving and should not be
    /// the one difference that renders as nothing.
    pub fn differences(before: &Self, after: &Self) -> Vec<GlobalDifference> {
        let mut found = Vec::new();
        let mut seen: Vec<(GlobalKind, &str)> = Vec::new();

        for (kind, name) in before.names().chain(after.names()) {
            if seen.contains(&(kind, name)) {
                continue;
            }
            seen.push((kind, name));
            let was = before.value(kind, name);
            let now = after.value(kind, name);
            if was != now {
                found.push(GlobalDifference {
                    kind,
                    name: name.to_owned(),
                    before: was,
                    after: now,
                });
            }
        }
        found
    }

    /// Projects a `GLOBALVARS.res` root struct.
    ///
    /// Infallible: a missing or short value block reads as the engine's own
    /// zero baseline rather than as an error.
    pub fn from_root(root: &GffStruct) -> Self {
        Self {
            booleans: Self::read_booleans(root),
            numbers: Self::read_numbers(root),
            locations: Self::read_locations(root),
            strings: Self::read_strings(root),
        }
    }

    fn read_booleans(root: &GffStruct) -> Vec<BooleanGlobal> {
        // The block gates the walk, so an absent one contributes no globals
        // rather than a catalogue of falses.
        let Some(block) = get_binary(root, "ValBoolean") else {
            return Vec::new();
        };
        catalogue(root, "CatBoolean", BOOLEAN_CAP)
            .into_iter()
            .enumerate()
            .map(|(slot, name)| BooleanGlobal {
                name,
                value: bit_at(block, slot),
            })
            .collect()
    }

    fn read_numbers(root: &GffStruct) -> Vec<NumberGlobal> {
        let Some(block) = get_binary(root, "ValNumber") else {
            return Vec::new();
        };
        catalogue(root, "CatNumber", NUMBER_CAP)
            .into_iter()
            .enumerate()
            .map(|(slot, name)| NumberGlobal {
                name,
                value: block.get(slot).copied().unwrap_or(0),
            })
            .collect()
    }

    fn read_locations(root: &GffStruct) -> Vec<LocationGlobal> {
        let Some(block) = get_binary(root, "ValLocation") else {
            return Vec::new();
        };
        catalogue(root, "CatLocation", LOCATION_SLOTS)
            .into_iter()
            .enumerate()
            .map(|(slot, name)| LocationGlobal {
                name,
                value: ScriptLocation::from_slot(block, slot),
            })
            .collect()
    }

    fn read_strings(root: &GffStruct) -> Vec<StringGlobal> {
        let Some(GffValue::List(values)) = root.field("ValString") else {
            return Vec::new();
        };
        catalogue(root, "CatString", STRING_CAP)
            .into_iter()
            .enumerate()
            .map(|(slot, name)| StringGlobal {
                name,
                value: values
                    .get(slot)
                    .map(|element| GvtStringValue::read_declared(element).value)
                    .unwrap_or_default(),
            })
            .collect()
    }

    /// Builds a `GLOBALVARS.res` root struct.
    ///
    /// Emits every modelled field. Each type is written past its cap the way
    /// the engine would read it: identifiers beyond the cap are dropped here
    /// rather than written for the loader to drop with a log.
    pub fn to_gff(&self) -> GffStruct {
        let mut root = GffStruct::new(-1);

        write_catalogue(
            &mut root,
            gff_label!("CatBoolean"),
            &self.booleans,
            BOOLEAN_CAP,
            |global| &global.name,
        );
        let mut bits = vec![0u8; (self.booleans.len().min(BOOLEAN_CAP) >> 3) + 1];
        for (slot, global) in self.booleans.iter().take(BOOLEAN_CAP).enumerate() {
            if global.value {
                bits[slot >> 3] |= 1u8 << (7 - (slot & 7));
            }
        }
        upsert_field(&mut root, gff_label!("ValBoolean"), GffValue::Binary(bits));

        write_catalogue(
            &mut root,
            gff_label!("CatNumber"),
            &self.numbers,
            NUMBER_CAP,
            |global| &global.name,
        );
        upsert_field(
            &mut root,
            gff_label!("ValNumber"),
            GffValue::Binary(
                self.numbers
                    .iter()
                    .take(NUMBER_CAP)
                    .map(|global| global.value)
                    .collect(),
            ),
        );

        write_catalogue(
            &mut root,
            gff_label!("CatLocation"),
            &self.locations,
            LOCATION_SLOTS,
            |global| &global.name,
        );
        let mut slots = vec![0u8; LOCATION_BLOCK_BYTES];
        for (slot, global) in self.locations.iter().take(LOCATION_SLOTS).enumerate() {
            global.value.write_slot(&mut slots, slot);
        }
        upsert_field(
            &mut root,
            gff_label!("ValLocation"),
            GffValue::Binary(slots),
        );

        write_catalogue(
            &mut root,
            gff_label!("CatString"),
            &self.strings,
            STRING_CAP,
            |global| &global.name,
        );
        let values = self
            .strings
            .iter()
            .take(STRING_CAP)
            .map(|global| {
                let mut element = GffStruct::new(0);
                GvtStringValue {
                    value: global.value.clone(),
                }
                .write_declared(&mut element);
                element
            })
            .collect();
        upsert_field(&mut root, gff_label!("ValString"), GffValue::List(values));

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::schema::{Absent, Field, HasSchema, Life, Shape, Silence};

    use std::fs;

    const SAVES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// The committed saves, each of which carries a globals sidecar.
    const FOLDERS: [&str; 4] = [
        "000000 - QUICKSAVE",
        "000001 - AUTOSAVE",
        "000007 - Game6",
        "000008 - Game7",
    ];

    fn globals_at(folder: &str) -> GlobalVars {
        let bytes = fs::read(format!("{SAVES}/{folder}/GLOBALVARS.res")).expect("fixture reads");
        let gff = rakata_formats::read_gff_from_bytes(&bytes).expect("fixture parses");
        GlobalVars::from_root(&gff.root)
    }

    #[test]
    fn an_empty_struct_reads_as_no_globals_at_all() {
        assert_eq!(
            GlobalVars::from_root(&GffStruct::new(-1)),
            GlobalVars::default()
        );
        assert!(GlobalVars::default().booleans.is_empty());
    }

    /// An absent value block takes its catalogue with it.
    ///
    /// The opposite reading, that a present catalogue with no block gives a
    /// list of falses, is what a reader ignoring the gate would produce, so
    /// the assertion has to be against the catalogue being populated.
    #[test]
    fn an_absent_value_block_contributes_no_globals_even_with_a_catalogue() {
        let mut root = GffStruct::new(-1);
        let mut entry = GffStruct::new(0);
        entry.push_field(
            gff_label!("Name"),
            GffValue::String("Tar_GortonAl".to_owned()),
        );
        root.push_field(gff_label!("CatBoolean"), GffValue::List(vec![entry]));

        assert!(GlobalVars::from_root(&root).booleans.is_empty());

        // And with the block there, the same catalogue does produce one.
        root.push_field(gff_label!("ValBoolean"), GffValue::Binary(vec![0]));
        assert_eq!(GlobalVars::from_root(&root).booleans.len(), 1);
    }

    #[test]
    fn booleans_pack_most_significant_bit_first() {
        let globals = GlobalVars {
            booleans: (0..9)
                .map(|slot| BooleanGlobal {
                    name: format!("g{slot}"),
                    value: slot == 0 || slot == 8,
                })
                .collect(),
            ..GlobalVars::default()
        };
        let root = globals.to_gff();
        let Some(GffValue::Binary(bits)) = root.field("ValBoolean") else {
            panic!("the boolean block was not written");
        };
        assert_eq!(bits.as_slice(), &[0b1000_0000, 0b1000_0000]);
        assert_eq!(GlobalVars::from_root(&root), globals);
    }

    #[test]
    fn the_location_block_is_written_whole_however_few_slots_are_used() {
        let globals = GlobalVars {
            locations: vec![LocationGlobal {
                name: "TAR_DUELCUT_START2".to_owned(),
                value: ScriptLocation {
                    position: [108.03, 84.36, 0.075],
                    orientation: [-1.0, 0.0, 0.0],
                },
            }],
            ..GlobalVars::default()
        };
        let root = globals.to_gff();
        let Some(GffValue::Binary(block)) = root.field("ValLocation") else {
            panic!("the location block was not written");
        };
        assert_eq!(block.len(), LOCATION_BLOCK_BYTES);
        assert!(
            block[LOCATION_SLOT_BYTES..].iter().all(|byte| *byte == 0),
            "the unused slots are not zero"
        );
        assert_eq!(GlobalVars::from_root(&root), globals);
    }

    /// The ceiling slot round-trips, so the block is sized for the last slot
    /// rather than one short of it.
    #[test]
    fn the_last_location_slot_round_trips() {
        let mut locations: Vec<LocationGlobal> = (0..LOCATION_SLOTS)
            .map(|slot| LocationGlobal {
                name: format!("loc{slot}"),
                value: ScriptLocation::default(),
            })
            .collect();
        locations[LOCATION_SLOTS - 1].value = ScriptLocation {
            position: [1.0, 2.0, 3.0],
            orientation: [4.0, 5.0, 6.0],
        };
        let globals = GlobalVars {
            locations,
            ..GlobalVars::default()
        };
        assert_eq!(GlobalVars::from_root(&globals.to_gff()), globals);
    }

    #[test]
    fn identifiers_past_a_cap_are_dropped_the_way_registration_drops_them() {
        let globals = GlobalVars {
            strings: (0..STRING_CAP + 2)
                .map(|slot| StringGlobal {
                    name: format!("s{slot}"),
                    value: format!("v{slot}"),
                })
                .collect(),
            ..GlobalVars::default()
        };
        let reread = GlobalVars::from_root(&globals.to_gff());
        assert_eq!(reread.strings.len(), STRING_CAP);
        assert_eq!(reread.strings[STRING_CAP - 1].value, "v4");
    }

    /// An entry with no name is kept rather than dropped, because dropping it
    /// would shift every later value against its slot.
    #[test]
    fn an_empty_catalogue_name_keeps_its_slot() {
        let globals = GlobalVars {
            numbers: vec![
                NumberGlobal {
                    name: String::new(),
                    value: 7,
                },
                NumberGlobal {
                    name: "counter".to_owned(),
                    value: 9,
                },
            ],
            ..GlobalVars::default()
        };
        let reread = GlobalVars::from_root(&globals.to_gff());
        assert_eq!(reread, globals);
        assert_eq!(reread.numbers[1].value, 9);
    }

    #[test]
    fn every_fixture_round_trips() {
        for folder in [
            "000000 - QUICKSAVE",
            "000001 - AUTOSAVE",
            "000007 - Game6",
            "000008 - Game7",
        ] {
            let globals = globals_at(folder);
            assert!(globals.booleans.len() > 1, "{folder} decoded no booleans");
            assert_eq!(
                GlobalVars::from_root(&globals.to_gff()),
                globals,
                "{folder} did not round trip"
            );
        }
    }

    /// The blob sizes a real file carries are what the layouts predict.
    #[test]
    fn a_rewritten_fixture_keeps_the_engines_block_sizes() {
        let globals = globals_at("000000 - QUICKSAVE");
        let root = globals.to_gff();

        let Some(GffValue::Binary(bits)) = root.field("ValBoolean") else {
            panic!("the boolean block was not written");
        };
        assert_eq!(bits.len(), (globals.booleans.len() >> 3) + 1);

        let Some(GffValue::Binary(bytes)) = root.field("ValNumber") else {
            panic!("the number block was not written");
        };
        assert_eq!(bytes.len(), globals.numbers.len());

        let Some(GffValue::Binary(block)) = root.field("ValLocation") else {
            panic!("the location block was not written");
        };
        assert_eq!(block.len(), LOCATION_BLOCK_BYTES);
    }

    /// Nothing in this schema is in the state meaning nobody looked.
    ///
    /// The old form asserted a citation on every entry, which was the same
    /// assertion by a different route: `Unexamined` was the only variant
    /// carrying none. Citations left the schema for the format pages, so the
    /// property is stated directly.
    #[test]
    fn no_entry_is_in_the_state_meaning_nobody_looked() {
        fn check(schema: &'static [Field], prefix: &str, reached: &mut usize) {
            for field in schema {
                let path = if prefix.is_empty() {
                    field.label.to_string()
                } else {
                    format!("{prefix}.{}", field.label.as_str())
                };
                *reached += 1;
                assert!(
                    !matches!(field.life, Life::Unexamined),
                    "{path}: liveness is unexamined"
                );
                assert!(
                    !matches!(field.absent, Absent::Silent(Silence::Unexamined, _)),
                    "{path}: absent-value is unexamined"
                );
                match field.shape {
                    Shape::Scalar(_) => {}
                    Shape::Struct { fields }
                    | Shape::List {
                        element: fields, ..
                    } => {
                        for part in fields {
                            check(part, &path, reached);
                        }
                    }
                }
            }
        }

        let mut reached = 0;
        check(GlobalVars::schema(), "", &mut reached);
        assert!(reached > 0, "the walk reached no entries");
    }

    /// A slot changes in place, and re-encoding puts it where the engine
    /// reads it from rather than anywhere else.
    ///
    /// The round trip is the point: a value block is positional, so an edit
    /// that wrote the right value into the wrong slot would still read back as
    /// a valid file with a different global set.
    #[test]
    fn a_written_slot_survives_a_round_trip_and_moves_nothing_else() {
        for folder in FOLDERS {
            let mut globals = globals_at(folder);
            let Some((kind, name)) = globals
                .names()
                .find(|(kind, _)| *kind == GlobalKind::Boolean)
                .map(|(kind, name)| (kind, name.to_owned()))
            else {
                continue;
            };
            let was = globals.value(kind, &name).expect("it was just listed");
            let GlobalValue::Boolean(flag) = was else {
                unreachable!("the boolean catalogue holds booleans")
            };

            globals
                .set(kind, &name, GlobalValue::Boolean(!flag))
                .expect("the name came out of the catalogue");
            let reread = GlobalVars::from_root(&globals.to_gff());
            assert_eq!(
                reread.value(kind, &name),
                Some(GlobalValue::Boolean(!flag)),
                "{folder}: the slot did not survive re-encoding"
            );

            // And exactly one global moved.
            let original = globals_at(folder);
            let moved = GlobalVars::differences(&original, &reread);
            assert_eq!(moved.len(), 1, "{folder}: {moved:?}");
            assert_eq!(moved[0].name, name);
            assert_eq!(moved[0].before, Some(GlobalValue::Boolean(flag)));
            assert_eq!(moved[0].after, Some(GlobalValue::Boolean(!flag)));
        }
    }

    /// A name the catalogue does not list is refused rather than appended.
    ///
    /// A global's slot is its position, so appending would shift every value
    /// after it and quietly change globals nobody touched.
    #[test]
    fn a_name_the_file_does_not_carry_is_refused() {
        let mut globals = globals_at(FOLDERS[0]);
        let before = globals.booleans.len();

        let refused = globals.set(
            GlobalKind::Boolean,
            "RAKATA_NOT_A_REAL_GLOBAL",
            GlobalValue::Boolean(true),
        );
        assert!(matches!(refused, Err(GlobalSlotError::NoSuchName { .. })));
        assert_eq!(globals.booleans.len(), before, "a slot was appended");

        // And a value of the wrong shape is refused before the name is even
        // looked for, so the two failures do not shadow each other.
        let name = globals.booleans[0].name.clone();
        assert!(matches!(
            globals.set(GlobalKind::Boolean, &name, GlobalValue::Number(3)),
            Err(GlobalSlotError::WrongShape { .. })
        ));
    }

    /// Two readings of the same file differ in nothing.
    ///
    /// The row a review pane must never show is one that says something
    /// changed when nothing did, and this file is decoded rather than
    /// addressed, so nothing else would catch it.
    #[test]
    fn an_untouched_file_has_no_differences() {
        for folder in FOLDERS {
            let differences = GlobalVars::differences(&globals_at(folder), &globals_at(folder));
            assert!(differences.is_empty(), "{folder}: {differences:?}");
        }
    }
}
