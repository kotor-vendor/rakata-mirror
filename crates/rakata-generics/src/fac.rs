//! FAC (`.fac`) typed generic wrapper.
//!
//! A FAC resource is the whole session's faction table: the roster of factions
//! and how each one feels about every other. There is one per session, keyed on
//! the resref `REPUTE`, not one per creature. Objects (`.utc`, `.utd`, ...)
//! carry only a faction id that indexes into this table.
//!
//! ## Field Layout
//! ```text
//! FAC root struct
//! +-- FactionList (List<Struct>)
//! |   +-- FactionName / FactionParentID / FactionGlobal
//! +-- RepList     (List<Struct>)
//!     +-- FactionID1 / FactionID2 / FactionRep
//! ```
//!
//! ## The sparse matrix
//!
//! Reputation is stored sparsely, and this is the one thing to get right.
//! **An absent pair means `100`, which is friendly, not `0`, which is
//! hostile.** Reading `RepList` directly and treating misses as zero turns the
//! entire galaxy against the player. Use [`Fac::reputation`], which applies the
//! baseline.
//!
//! `docs/src/formats/gff/fac.md` has the rule and how the engine rebuilds the
//! full matrix from it.

use std::io::{Cursor, Read, Write};

use rakata_formats::gff::{get_bool, get_string, get_u32, upsert_field};
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffStruct, GffValue,
};
use thiserror::Error;

/// Standing applied to any faction pair with no stored `RepList` entry.
///
/// The top of the friendly band, not a midpoint.
pub const DEFAULT_REPUTATION: u8 = 100;

/// Highest standing the engine will hold after its load-time clamp.
const MAX_REPUTATION: i64 = 100;

/// Typed FAC model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fac {
    /// Faction roster (`FactionList`). A faction's id is its index here.
    pub factions: Vec<FacFaction>,
    /// Stored pairwise standings (`RepList`). Sparse: see [`Fac::reputation`].
    pub reputations: Vec<FacReputation>,
}

impl Fac {
    /// Creates an empty faction table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns how `source` regards `target`.
    ///
    /// Applies the sparse-matrix rule: a pair with no stored entry is
    /// [`DEFAULT_REPUTATION`]. Ids are faction indices into
    /// [`Self::factions`]; an id no faction occupies still answers with the
    /// baseline, matching the engine rebuilding its matrix before applying
    /// overrides.
    pub fn reputation(&self, source: u32, target: u32) -> u8 {
        self.reputations
            .iter()
            .find(|entry| entry.source == source && entry.target == target)
            .map_or(DEFAULT_REPUTATION, FacReputation::effective_standing)
    }

    /// Returns how `source` reacts to `target`.
    pub fn reaction(&self, source: u32, target: u32) -> FacReaction {
        FacReaction::from_standing(self.reputation(source, target))
    }

    /// Returns the faction at `id`, when the roster has one.
    pub fn faction(&self, id: u32) -> Option<&FacFaction> {
        usize::try_from(id).ok().and_then(|i| self.factions.get(i))
    }

    /// Builds typed FAC data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns an error when the container is not a FAC (or generic GFF), or
    /// when `FactionList` / `RepList` are present but are not lists.
    pub fn from_gff(gff: &Gff) -> Result<Self, FacError> {
        if gff.file_type != *b"FAC " && gff.file_type != *b"GFF " {
            return Err(FacError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;
        Ok(Self {
            factions: read_list(root, "FactionList", FacFaction::from_struct)?,
            reputations: read_list(root, "RepList", FacReputation::from_struct)?,
        })
    }

    /// Converts this typed FAC value into a GFF container.
    ///
    /// Writes the table the way the engine's own writer does, which means
    /// pairs at the default standing are dropped rather than emitted. The two
    /// forms are identical to the engine, but other tools read these files
    /// too, and a diff against a vanilla save should not show pairs the game
    /// would never have written.
    ///
    /// Only pairs whose *effective* standing is the default are dropped, so a
    /// deliberately out-of-range value is still written out.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(
            &mut root,
            "FactionList",
            GffValue::List(
                self.factions
                    .iter()
                    .enumerate()
                    .map(|(index, faction)| faction.to_struct(index))
                    .collect(),
            ),
        );
        upsert_field(
            &mut root,
            "RepList",
            GffValue::List(
                self.reputations
                    .iter()
                    .filter(|entry| entry.effective_standing() != DEFAULT_REPUTATION)
                    .enumerate()
                    .map(|(index, entry)| entry.to_struct(index))
                    .collect(),
            ),
        );

        Gff::new(*b"FAC ", root)
    }
}

/// Reads one list field, mapping each element through `build`.
fn read_list<T>(
    root: &GffStruct,
    label: &'static str,
    build: impl Fn(&GffStruct) -> T,
) -> Result<Vec<T>, FacError> {
    match root.field(label) {
        Some(GffValue::List(entries)) => Ok(entries.iter().map(build).collect()),
        Some(_) => Err(FacError::TypeMismatch {
            field: label,
            expected: "List",
        }),
        None => Ok(Vec::new()),
    }
}

/// One faction from the `FactionList`.
///
/// The faction's own id is its position in the list and is not stored on the
/// element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacFaction {
    /// Display/lookup name (`FactionName`).
    pub name: String,
    /// Parent faction id (`FactionParentID`).
    ///
    /// Kept as a raw id. Every one of the 21 factions in all four committed
    /// save fixtures carries `0xFFFFFFFF`, which looks like a no-parent
    /// sentinel, but that reading has not been confirmed against the binary
    /// and the engine audit does not record a meaning for it. Modelling this
    /// as an absent parent would encode the guess; widening to an `Option`
    /// later costs nothing if an audit confirms it.
    pub parent_id: u32,
    /// Whether this is one of the standard shared factions (`FactionGlobal`).
    ///
    /// Absent on load means `true`.
    pub global: bool,
}

impl Default for FacFaction {
    fn default() -> Self {
        Self {
            name: String::new(),
            // Reads a literal 0 on the save-load path. The 0xFFFFFFFF this
            // used to substitute belongs to the fresh-game seeding path, which
            // hardcodes it for every faction it creates from repute.2da. A
            // value from a different code path entirely, not this one.
            parent_id: u32::MAX,
            // The engine's load-time default for a missing field.
            global: true,
        }
    }
}

impl FacFaction {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            name: get_string(structure, "FactionName").unwrap_or_default(),
            parent_id: get_u32(structure, "FactionParentID").unwrap_or(0),
            global: get_bool(structure, "FactionGlobal").unwrap_or(true),
        }
    }

    fn to_struct(&self, index: usize) -> GffStruct {
        let mut structure = GffStruct::new(i32::try_from(index).expect("faction index fits i32"));
        upsert_field(
            &mut structure,
            "FactionName",
            GffValue::String(self.name.clone()),
        );
        upsert_field(
            &mut structure,
            "FactionParentID",
            GffValue::UInt32(self.parent_id),
        );
        upsert_field(
            &mut structure,
            "FactionGlobal",
            GffValue::UInt16(u16::from(self.global)),
        );
        structure
    }
}

/// One stored standing from the `RepList`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacReputation {
    /// Source faction id (`FactionID1`).
    pub source: u32,
    /// Target faction id (`FactionID2`).
    pub target: u32,
    /// How `source` regards `target` (`FactionRep`), as stored.
    ///
    /// Kept as written rather than clamped, so a file carrying an
    /// out-of-range value still shows it. The engine clamps to `0`-`100` when
    /// it loads; [`Self::effective_standing`] applies that.
    pub standing: i32,
}

impl FacReputation {
    /// Returns the standing the engine would hold after its load-time clamp.
    ///
    /// Values at or above `101` become `100`, negatives become `0`.
    pub fn effective_standing(&self) -> u8 {
        u8::try_from(i64::from(self.standing).clamp(0, MAX_REPUTATION))
            .unwrap_or(DEFAULT_REPUTATION)
    }

    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            source: get_u32(structure, "FactionID1").unwrap_or(0),
            target: get_u32(structure, "FactionID2").unwrap_or(0),
            standing: read_standing(structure),
        }
    }

    fn to_struct(&self, index: usize) -> GffStruct {
        let mut structure =
            GffStruct::new(i32::try_from(index).expect("reputation index fits i32"));
        upsert_field(&mut structure, "FactionID1", GffValue::UInt32(self.source));
        upsert_field(&mut structure, "FactionID2", GffValue::UInt32(self.target));
        upsert_field(
            &mut structure,
            "FactionRep",
            // Back to the bit pattern it was read from, so a stored negative
            // survives the trip unchanged.
            GffValue::UInt32(u32::from_ne_bytes(self.standing.to_ne_bytes())),
        );
        structure
    }
}

/// Reads `FactionRep` with the engine's signedness.
///
/// The field is written as a DWORD, but the engine interprets it as signed.
/// That distinction changes the answer: a stored `-1` reaches us as
/// `0xFFFFFFFF`, and reading it unsigned would make it four billion, which
/// clamps *up* to `100` (friendly) when the engine clamps it *down* to `0`
/// (hostile). Signedness is how the field is read correctly; the range clamp
/// is a separate step and belongs to [`FacReputation::effective_standing`].
fn read_standing(structure: &GffStruct) -> i32 {
    match structure.field("FactionRep") {
        Some(GffValue::UInt32(value)) => i32::from_ne_bytes(value.to_ne_bytes()),
        Some(GffValue::Int32(value)) => *value,
        Some(GffValue::UInt16(value)) => i32::from(*value),
        Some(GffValue::Int16(value)) => i32::from(*value),
        Some(GffValue::UInt8(value)) => i32::from(*value),
        Some(GffValue::Int8(value)) => i32::from(*value),
        _ => i32::from(DEFAULT_REPUTATION),
    }
}

/// How a standing reads at the script layer.
///
/// The same `10` and `90` boundaries decide whether an NPC treats you as an
/// enemy, whether a mine arms against you, and whether a faction-owned
/// placeable, door or trigger is usable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FacReaction {
    /// `0`-`10`: treated as an enemy.
    Hostile,
    /// `11`-`89`: neither friend nor enemy.
    Neutral,
    /// `90`-`100`: treated as a friend.
    Friendly,
}

impl FacReaction {
    /// Classifies a `0`-`100` standing into its reaction band.
    pub fn from_standing(standing: u8) -> Self {
        match standing {
            0..=10 => Self::Hostile,
            11..=89 => Self::Neutral,
            _ => Self::Friendly,
        }
    }
}

/// Errors produced while reading or writing typed FAC data.
#[derive(Debug, Error)]
pub enum FacError {
    /// Source file type is not supported by this parser.
    #[error("unsupported FAC file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A container field had an unexpected runtime type.
    #[error("FAC field `{field}` has incompatible type (expected {expected})")]
    TypeMismatch {
        /// Field label where the mismatch occurred.
        field: &'static str,
        /// Expected runtime value kind.
        expected: &'static str,
    },
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed FAC data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_fac<R: Read>(reader: &mut R) -> Result<Fac, FacError> {
    let gff = read_gff(reader)?;
    Fac::from_gff(&gff)
}

/// Reads typed FAC data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_fac_from_bytes(bytes: &[u8]) -> Result<Fac, FacError> {
    let gff = read_gff_from_bytes(bytes)?;
    Fac::from_gff(&gff)
}

/// Writes typed FAC data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, fac))
)]
pub fn write_fac<W: Write>(writer: &mut W, fac: &Fac) -> Result<(), FacError> {
    let gff = fac.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed FAC data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(fac)))]
pub fn write_fac_to_vec(fac: &Fac) -> Result<Vec<u8>, FacError> {
    let mut cursor = Cursor::new(Vec::new());
    write_fac(&mut cursor, fac)?;
    Ok(cursor.into_inner())
}

impl GffSchema for Fac {
    fn schema() -> &'static [FieldSchema] {
        static FACTION_CHILDREN: &[FieldSchema] = &[
            FieldSchema {
                label: "FactionName",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("fac.md: FactionName defaults to a literal empty string when absent, unconditionally; an empty name stays in the roster but matches none of the six special named roles")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "FactionParentID",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("fac.md: LoadFactionsFromSaveGame reads the field through the ordinary reader with a literal 0 default; the 0xFFFFFFFF every real save carries belongs to the fresh-game seeding path, which never calls a field reader for it")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "FactionGlobal",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(1), DocCitation::new("fac.md: a missing FactionGlobal defaults to 1, global")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
        ];
        static REP_CHILDREN: &[FieldSchema] = &[
            FieldSchema {
                label: "FactionID1",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("fac.md: defaults to a literal 0, which passes the row check as a legitimate faction index, so the entry is written against faction 0 rather than dropped")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "FactionID2",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("fac.md: defaults to a literal 0, which fails the strictly-greater-than-zero check the write is gated on, so the whole entry is silently skipped")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "FactionRep",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: true,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("fac.md: an absent FactionRep on a present entry writes a standing of 0, hostile, into the matrix; separately the loader reuses one found-flag per entry and checks it only after this read, so the absence also truncates every RepList entry that follows")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
        ];
        static SCHEMA: &[FieldSchema] = &[
            FieldSchema {
                label: "FactionList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(FACTION_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "RepList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("fac.md: reputation is stored sparsely and an absent list leaves every pair at the rebuilt baseline of 100"), ReaderSubstitute::NotDerived),
                children: Some(REP_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Fac {
        Fac {
            factions: vec![
                FacFaction {
                    name: "PLAYER".to_string(),
                    ..FacFaction::default()
                },
                FacFaction {
                    name: "Hostile".to_string(),
                    parent_id: 0,
                    global: false,
                },
            ],
            reputations: vec![FacReputation {
                source: 0,
                target: 1,
                standing: 5,
            }],
        }
    }

    #[test]
    fn round_trips_through_gff() {
        let fac = sample();

        let bytes = write_fac_to_vec(&fac).expect("writes");
        let parsed = read_fac_from_bytes(&bytes).expect("reads back");

        assert_eq!(parsed, fac);
    }

    #[test]
    fn an_absent_pair_is_friendly_not_hostile() {
        let fac = sample();

        // Stored the other way round only; 1 -> 0 has no entry.
        assert_eq!(fac.reputation(0, 1), 5);
        assert_eq!(fac.reputation(1, 0), DEFAULT_REPUTATION);
        assert_eq!(fac.reaction(1, 0), FacReaction::Friendly);
        assert_eq!(fac.reaction(0, 1), FacReaction::Hostile);
    }

    #[test]
    fn an_unknown_faction_id_still_answers_with_the_baseline() {
        let fac = sample();

        assert_eq!(fac.reputation(99, 42), DEFAULT_REPUTATION);
        assert!(fac.faction(99).is_none());
    }

    #[test]
    fn reaction_bands_match_the_documented_boundaries() {
        assert_eq!(FacReaction::from_standing(0), FacReaction::Hostile);
        assert_eq!(FacReaction::from_standing(10), FacReaction::Hostile);
        assert_eq!(FacReaction::from_standing(11), FacReaction::Neutral);
        assert_eq!(FacReaction::from_standing(89), FacReaction::Neutral);
        assert_eq!(FacReaction::from_standing(90), FacReaction::Friendly);
        assert_eq!(FacReaction::from_standing(100), FacReaction::Friendly);
    }

    #[test]
    fn a_missing_faction_global_defaults_to_true() {
        let mut structure = GffStruct::new(0);
        structure.push_field("FactionName", GffValue::String("X".to_string()));

        assert!(FacFaction::from_struct(&structure).global);
    }

    #[test]
    fn a_negative_standing_reads_as_negative_not_as_four_billion() {
        // Written as a DWORD, -1 arrives as 0xFFFFFFFF. Read unsigned it would
        // become u32::MAX and clamp up to friendly.
        let mut structure = GffStruct::new(0);
        structure.push_field("FactionRep", GffValue::UInt32(u32::MAX));

        assert_eq!(read_standing(&structure), -1);
    }

    #[test]
    fn out_of_range_standings_are_kept_but_clamp_when_asked() {
        let hostile = FacReputation {
            source: 0,
            target: 1,
            standing: -1,
        };
        let over = FacReputation {
            source: 0,
            target: 2,
            standing: 500,
        };

        // Stored as written...
        assert_eq!(hostile.standing, -1);
        assert_eq!(over.standing, 500);
        // ...and clamped only where the engine would.
        assert_eq!(hostile.effective_standing(), 0);
        assert_eq!(over.effective_standing(), 100);
    }

    #[test]
    fn a_pair_at_the_default_is_not_written() {
        let fac = Fac {
            factions: vec![FacFaction::default()],
            reputations: vec![
                FacReputation {
                    source: 0,
                    target: 0,
                    standing: i32::from(DEFAULT_REPUTATION),
                },
                FacReputation {
                    source: 0,
                    target: 1,
                    standing: 5,
                },
            ],
        };

        let bytes = write_fac_to_vec(&fac).expect("writes");
        let parsed = read_fac_from_bytes(&bytes).expect("reads back");

        // The default pair is dropped the way the engine's writer drops it;
        // reading it back still answers with the baseline.
        assert_eq!(parsed.reputations.len(), 1);
        assert_eq!(parsed.reputations[0].target, 1);
        assert_eq!(parsed.reputation(0, 0), DEFAULT_REPUTATION);
    }

    #[test]
    fn an_out_of_range_standing_survives_a_round_trip() {
        let fac = Fac {
            factions: vec![FacFaction::default()],
            reputations: vec![FacReputation {
                source: 0,
                target: 0,
                standing: -12,
            }],
        };

        let bytes = write_fac_to_vec(&fac).expect("writes");
        let parsed = read_fac_from_bytes(&bytes).expect("reads back");

        assert_eq!(parsed.reputations[0].standing, -12);
    }

    #[test]
    fn a_non_list_faction_field_is_rejected() {
        let mut root = GffStruct::new(-1);
        root.push_field("FactionList", GffValue::UInt32(7));
        let gff = Gff::new(*b"FAC ", root);

        let error = Fac::from_gff(&gff).expect_err("not a list");

        assert!(matches!(
            error,
            FacError::TypeMismatch {
                field: "FactionList",
                ..
            }
        ));
    }

    #[test]
    fn an_unrelated_file_type_is_rejected() {
        let gff = Gff::new(*b"UTC ", GffStruct::new(-1));

        assert!(matches!(
            Fac::from_gff(&gff),
            Err(FacError::UnsupportedFileType(_))
        ));
    }

    #[test]
    fn an_empty_table_reads_as_empty_rather_than_failing() {
        let gff = Gff::new(*b"FAC ", GffStruct::new(-1));

        let fac = Fac::from_gff(&gff).expect("empty FAC is valid");

        assert!(fac.factions.is_empty());
        assert!(fac.reputations.is_empty());
    }
}
