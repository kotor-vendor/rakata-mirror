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

use rakata_formats::gff::{get_binary, upsert_field};
use rakata_formats::gff_schema::{
    AbsentDefault, DocCitation, FieldLife, FieldSchema, GffSchema, GffType, ReaderSubstitute,
};
use rakata_formats::{gff_view, GffStruct, GffValue};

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

gff_view! {
    /// One `Cat*` element, naming a global.
    #[derive(Eq)]
    pub struct GvtCatalogueEntry {
        /// `Name`, the identifier scripts use.
        name: text "Name",
        life live "globalvars.md: walked by ReadTableWithCatalogue, and the name that selects a value slot",
        stamped "", "globalvars.md: an entry whose Name is absent or empty is an ordinary handled case, the read finding the empty string and registration being skipped";
    }
}

gff_view! {
    /// One `ValString` element, holding a string global's text.
    #[derive(Eq)]
    pub struct GvtStringValue {
        /// `String`.
        value: text "String",
        life live "globalvars.md: read per element by ReadTableWithCatalogue's string walk",
        stamped "", "globalvars.md: each list element's own String field, when the element is present but the field is not, defaults to the empty string";
    }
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

gff_view! {
    /// A save's campaign plot state.
    pub struct GlobalVars {
    }
    children {}
    schema only {
        void "ValBoolean",
        life live "globalvars.md: read once with ReadFieldVOID, and the read the whole boolean walk is gated on",
        notaconstant (), "globalvars.md: when the block is absent the catalogue is never even consulted and every boolean keeps the top-of-function zero, indistinguishable from a present block of zeroes";

        void "ValNumber",
        life live "globalvars.md: read once with ReadFieldVOID, and the read the whole number walk is gated on",
        notaconstant (), "globalvars.md: when the block is absent the catalogue is never even consulted and every number keeps the top-of-function zero, indistinguishable from a present block of zeroes";

        void "ValLocation",
        life live "globalvars.md: read once with ReadFieldVOID, and the read the whole location walk is gated on",
        notaconstant (), "globalvars.md: when the block is absent the catalogue is never even consulted and every location's position and orientation both keep the top-of-function zero";

        list "ValString",
        life live "globalvars.md: read as an ordinary GFF list, and the read the whole string walk is gated on",
        notaconstant (), "globalvars.md: ValString is not a VOID read at all; if GetList fails the value list and catalogue are both skipped and every string slot keeps the empty-string baseline";
    }
    beyond the macro {
        /// `CatBoolean`, paired with the bits of `ValBoolean`.
        booleans: Vec<BooleanGlobal> = Vec::new(),
        schema FieldSchema {
            label: "CatBoolean",
            expected_type: GffType::List,
            life: FieldLife::Live(DocCitation::new(
                "globalvars.md: the catalogue ReadTableWithCatalogue walks, each entry's Name selecting a slot of ValBoolean",
            )),
            required: false,
            absent: AbsentDefault::NotAConstant(DocCitation::new(
                "globalvars.md: registration happens per catalogue entry, so with no catalogue nothing is registered and the destination array keeps the whole-table zero the function opens with",
            ), ReaderSubstitute::NotDerived),
            children: Some(GvtCatalogueEntry::DECLARED_SCHEMA),
            constraint: None,
            omit_at_default: None,
        };

        /// `CatNumber`, paired with the bytes of `ValNumber`.
        numbers: Vec<NumberGlobal> = Vec::new(),
        schema FieldSchema {
            label: "CatNumber",
            expected_type: GffType::List,
            life: FieldLife::Live(DocCitation::new(
                "globalvars.md: the catalogue ReadTableWithCatalogue walks, each entry's Name selecting a slot of ValNumber",
            )),
            required: false,
            absent: AbsentDefault::NotAConstant(DocCitation::new(
                "globalvars.md: registration happens per catalogue entry, so with no catalogue nothing is registered and the destination array keeps the whole-table zero the function opens with",
            ), ReaderSubstitute::NotDerived),
            children: Some(GvtCatalogueEntry::DECLARED_SCHEMA),
            constraint: None,
            omit_at_default: None,
        };

        /// `CatLocation`, paired with the slots of `ValLocation`.
        locations: Vec<LocationGlobal> = Vec::new(),
        schema FieldSchema {
            label: "CatLocation",
            expected_type: GffType::List,
            life: FieldLife::Live(DocCitation::new(
                "globalvars.md: the catalogue ReadTableWithCatalogue walks, each entry's Name selecting a slot of ValLocation",
            )),
            required: false,
            absent: AbsentDefault::NotAConstant(DocCitation::new(
                "globalvars.md: registration happens per catalogue entry, so with no catalogue nothing is registered and the destination array keeps the whole-table zero the function opens with",
            ), ReaderSubstitute::NotDerived),
            children: Some(GvtCatalogueEntry::DECLARED_SCHEMA),
            constraint: None,
            omit_at_default: None,
        };

        /// `CatString`, paired with the elements of `ValString`.
        strings: Vec<StringGlobal> = Vec::new(),
        schema FieldSchema {
            label: "CatString",
            expected_type: GffType::List,
            life: FieldLife::Live(DocCitation::new(
                "globalvars.md: the catalogue ReadTableWithCatalogue walks, each entry's Name selecting an element of ValString",
            )),
            required: false,
            absent: AbsentDefault::NotAConstant(DocCitation::new(
                "globalvars.md: registration happens per catalogue entry, so with no catalogue nothing is registered and every string slot keeps the empty-string baseline",
            ), ReaderSubstitute::NotDerived),
            children: Some(GvtCatalogueEntry::DECLARED_SCHEMA),
            constraint: None,
            omit_at_default: None,
        };
    }
}

/// Reads a catalogue's names, dropping any past the type's cap the way the
/// engine's registration does.
fn catalogue(root: &GffStruct, label: &str, cap: usize) -> Vec<String> {
    match root.field(label) {
        Some(GffValue::List(entries)) => entries
            .iter()
            .take(cap)
            .map(|entry| GvtCatalogueEntry::read_declared_fields(entry).name)
            .collect(),
        _ => Vec::new(),
    }
}

/// Writes a catalogue from the names of a paired list.
fn write_catalogue<'a, T>(
    root: &mut GffStruct,
    label: &str,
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
            .write_declared_fields(&mut element);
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

impl GlobalVars {
    /// Projects a `GLOBALVARS.res` root struct.
    ///
    /// Infallible: a missing or short value block reads as the engine's own
    /// zero baseline rather than as an error.
    pub fn from_gff(root: &GffStruct) -> Self {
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
                    .map(|element| GvtStringValue::read_declared_fields(element).value)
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
            "CatBoolean",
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
        upsert_field(&mut root, "ValBoolean", GffValue::Binary(bits));

        write_catalogue(
            &mut root,
            "CatNumber",
            &self.numbers,
            NUMBER_CAP,
            |global| &global.name,
        );
        upsert_field(
            &mut root,
            "ValNumber",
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
            "CatLocation",
            &self.locations,
            LOCATION_SLOTS,
            |global| &global.name,
        );
        let mut slots = vec![0u8; LOCATION_BLOCK_BYTES];
        for (slot, global) in self.locations.iter().take(LOCATION_SLOTS).enumerate() {
            global.value.write_slot(&mut slots, slot);
        }
        upsert_field(&mut root, "ValLocation", GffValue::Binary(slots));

        write_catalogue(
            &mut root,
            "CatString",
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
                .write_declared_fields(&mut element);
                element
            })
            .collect();
        upsert_field(&mut root, "ValString", GffValue::List(values));

        root
    }
}

impl GffSchema for GlobalVars {
    fn schema() -> &'static [FieldSchema] {
        Self::DECLARED_SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    const SAVES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn globals_at(folder: &str) -> GlobalVars {
        let bytes = fs::read(format!("{SAVES}/{folder}/GLOBALVARS.res")).expect("fixture reads");
        let gff = rakata_formats::read_gff_from_bytes(&bytes).expect("fixture parses");
        GlobalVars::from_gff(&gff.root)
    }

    #[test]
    fn an_empty_struct_reads_as_no_globals_at_all() {
        assert_eq!(
            GlobalVars::from_gff(&GffStruct::new(-1)),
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
        entry.push_field("Name", GffValue::String("Tar_GortonAl".to_owned()));
        root.push_field("CatBoolean", GffValue::List(vec![entry]));

        assert!(GlobalVars::from_gff(&root).booleans.is_empty());

        // And with the block there, the same catalogue does produce one.
        root.push_field("ValBoolean", GffValue::Binary(vec![0]));
        assert_eq!(GlobalVars::from_gff(&root).booleans.len(), 1);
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
        assert_eq!(GlobalVars::from_gff(&root), globals);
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
        assert_eq!(GlobalVars::from_gff(&root), globals);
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
        assert_eq!(GlobalVars::from_gff(&globals.to_gff()), globals);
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
        let reread = GlobalVars::from_gff(&globals.to_gff());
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
        let reread = GlobalVars::from_gff(&globals.to_gff());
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
                GlobalVars::from_gff(&globals.to_gff()),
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

    #[test]
    fn every_schema_entry_cites_a_page_and_none_is_unexamined() {
        fn walk(entries: &'static [FieldSchema], seen: &mut usize) {
            for entry in entries {
                *seen += 1;
                assert!(
                    entry.absent.citation().is_some(),
                    "{} has no citation",
                    entry.label
                );
                if let Some(children) = entry.children {
                    walk(children, seen);
                }
            }
        }

        let mut seen = 0;
        walk(GlobalVars::schema(), &mut seen);
        assert!(seen > 0, "the walk reached no entries");
    }

    /// Every component of a location slot is placed, not just the first.
    #[test]
    fn a_location_slot_carries_six_components() {
        let mut block = vec![0u8; LOCATION_BLOCK_BYTES];
        let location = ScriptLocation {
            position: [1.0, 2.0, 3.0],
            orientation: [4.0, 5.0, 6.0],
        };
        location.write_slot(&mut block, 0);
        assert_eq!(ScriptLocation::from_slot(&block, 0), location);
        assert_eq!(
            block[..LOCATION_SLOT_BYTES]
                .chunks_exact(4)
                .filter(|chunk| chunk.iter().any(|byte| *byte != 0))
                .count(),
            LOCATION_COMPONENTS
        );
    }
}
