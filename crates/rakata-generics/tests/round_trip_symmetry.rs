//! Every typed view must write back what it read.
//!
//! Populate every field a view's schema declares with a distinctive value,
//! parse it, write it, and parse again. A field the view reads but never
//! writes comes back as its default on the second parse, so the two typed
//! values differ and the test fails.
//!
//! This needs no fixtures at all, which is what makes it cheap enough to run
//! for all fourteen views. It found nothing on its own the first time it was
//! written, but the defect it is shaped around is real: `SavedCreature` read
//! `ItemList` and `Equip_ItemList` and wrote neither, so a creature's whole
//! inventory disappeared on a round-trip.
//!
//! ## What it cannot catch
//!
//! Anything self-consistent. A view that reads and writes the same wrong
//! label, or the same wrong type, round-trips perfectly and passes here. That
//! is the corpus tests' job, since only real engine output can tell a
//! plausible label from a real one.
//!
//! A field the schema declares but the view deliberately ignores never
//! reaches the typed value, so it cannot make this fail. The projection rule
//! makes that a design choice rather than a defect, and the guard respects
//! it. Write-only fields are likewise not flagged, which matters because
//! "written but recomputed rather than stored" is a legitimate category.

use rakata_formats::gff_schema::{FieldConstraint, FieldSchema, GffSchema, GffType};
use rakata_formats::{Gff, GffLocalizedString, GffLocalizedSubstring, GffStruct, GffValue};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

use rakata_core::{ResRef, StrRef};

/// Hands out a different value for every field, so a view that crosses two
/// labels of the same type fails here rather than passing by coincidence.
struct Distinct(u32);

impl Distinct {
    fn next(&mut self) -> u32 {
        self.0 += 1;
        self.0
    }

    /// A value inside the field's declared range, since a view is entitled to
    /// clamp out-of-range input and that would not be a symmetry defect.
    fn int_within(&mut self, constraint: Option<&FieldConstraint>, lo: i64, hi: i64) -> i64 {
        let (lo, hi) = match constraint {
            Some(FieldConstraint::RangeInt(min, max)) => ((*min).max(lo), (*max).min(hi)),
            _ => (lo, hi),
        };
        if lo >= hi {
            return lo;
        }
        // Avoid the low end of the range: a great many defaults are zero, and
        // a value equal to the default cannot distinguish "written" from
        // "never written".
        let span = hi.saturating_sub(lo).max(1);
        lo + 1 + i64::from(self.next() % u32::try_from(span).unwrap_or(u32::MAX)) % span.max(1)
    }

    fn float_within(&mut self, constraint: Option<&FieldConstraint>) -> f64 {
        let n = f64::from(self.next() % 500);
        match constraint {
            Some(FieldConstraint::RangeFloat(min, max)) => {
                let span = max - min;
                if span <= 0.0 {
                    *min
                } else {
                    min + (n % span) + span / 8.0
                }
            }
            Some(FieldConstraint::RangeInt(min, max)) => {
                let span = (max - min).max(1);
                #[allow(clippy::as_conversions)]
                // CLIPPY: a schema range wider than f64 cannot occur; these
                // are engine field bounds, all well inside i32.
                {
                    *min as f64 + (n % span as f64)
                }
            }
            None => n + 0.25,
        }
    }
}

/// Builds a struct carrying every field the schema declares.
fn populate(schema: &[FieldSchema], values: &mut Distinct) -> GffStruct {
    let mut structure = GffStruct::new(0);
    for field in schema {
        structure.push_field(field.label, value_for(field, values));
    }
    structure
}

fn value_for(field: &FieldSchema, values: &mut Distinct) -> GffValue {
    let constraint = field.constraint.as_ref();
    match field.expected_type {
        GffType::UInt8 => GffValue::UInt8(
            u8::try_from(values.int_within(constraint, 0, 250)).expect("bounded to u8 range"),
        ),
        GffType::Int8 => GffValue::Int8(
            i8::try_from(values.int_within(constraint, 0, 120)).expect("bounded to i8 range"),
        ),
        GffType::UInt16 => GffValue::UInt16(
            u16::try_from(values.int_within(constraint, 0, 60_000)).expect("bounded to u16 range"),
        ),
        GffType::Int16 => GffValue::Int16(
            i16::try_from(values.int_within(constraint, 0, 30_000)).expect("bounded to i16 range"),
        ),
        GffType::UInt32 => GffValue::UInt32(
            u32::try_from(values.int_within(constraint, 0, 2_000_000)).expect("bounded to u32"),
        ),
        GffType::Int32 => GffValue::Int32(
            i32::try_from(values.int_within(constraint, 0, 2_000_000)).expect("bounded to i32"),
        ),
        GffType::UInt64 => GffValue::UInt64(
            u64::try_from(values.int_within(constraint, 0, 4_000_000)).expect("bounded to u64"),
        ),
        GffType::Int64 => GffValue::Int64(values.int_within(constraint, 0, 4_000_000)),
        GffType::Single => {
            #[allow(clippy::as_conversions)]
            // CLIPPY: schema float bounds are engine field ranges, all well
            // inside f32; there is no lossless f64 -> f32 conversion to use.
            GffValue::Single(values.float_within(constraint) as f32)
        }
        GffType::Double => GffValue::Double(values.float_within(constraint)),
        GffType::String => GffValue::String(format!("s{}", values.next())),
        GffType::ResRef => GffValue::ResRef(
            ResRef::new(format!("r{}", values.next())).expect("generated resref is valid"),
        ),
        GffType::LocalizedString => {
            let n = values.next();
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: StrRef::from_index(n % 100_000).expect("index is in range"),
                substrings: vec![GffLocalizedSubstring {
                    string_id: 0,
                    text: format!("t{n}"),
                }],
            })
        }
        GffType::Binary => {
            let n = values.next();
            GffValue::Binary(vec![u8::try_from(n % 250).expect("bounded"), 1, 2, 3])
        }
        GffType::Vector3 => GffValue::Vector3([
            f32::from(u8::try_from(values.next() % 200).expect("bounded")) + 0.5,
            f32::from(u8::try_from(values.next() % 200).expect("bounded")) + 0.5,
            f32::from(u8::try_from(values.next() % 200).expect("bounded")) + 0.5,
        ]),
        GffType::Vector4 => GffValue::Vector4([
            f32::from(u8::try_from(values.next() % 200).expect("bounded")) + 0.5,
            f32::from(u8::try_from(values.next() % 200).expect("bounded")) + 0.5,
            f32::from(u8::try_from(values.next() % 200).expect("bounded")) + 0.5,
            f32::from(u8::try_from(values.next() % 200).expect("bounded")) + 0.5,
        ]),
        GffType::Struct => GffValue::Struct(Box::new(match field.children {
            Some(children) => populate(children, values),
            None => GffStruct::new(0),
        })),
        // Two elements rather than one: a writer that drops all but the first,
        // or one that loses element order, shows up only with more than one.
        GffType::List => GffValue::List(match field.children {
            Some(children) => (0..2)
                .map(|index| {
                    let mut element = populate(children, values);
                    element.struct_id = index;
                    element
                })
                .collect(),
            None => Vec::new(),
        }),
    }
}

/// Every view accepts the generic `GFF ` magic alongside its own.
fn populated_gff<T: GffSchema>() -> Gff {
    let mut values = Distinct(0);
    let mut root = populate(T::schema(), &mut values);
    root.struct_id = -1;
    Gff::new(*b"GFF ", root)
}

/// Parses a fully-populated file, writes it back, and parses again. The two
/// typed values must agree.
macro_rules! symmetry {
    ($name:ident, $view:ty) => {
        #[test]
        fn $name() {
            let gff = populated_gff::<$view>();

            let parsed = <$view>::from_gff(&gff).expect("populated schema must parse");
            let reparsed =
                <$view>::from_gff(&parsed.to_gff()).expect("what the view writes must parse back");

            assert_eq!(
                reparsed, parsed,
                concat!(
                    stringify!($view),
                    " changed across a write: a field it reads is not written back"
                )
            );
        }
    };
}

symmetry!(are_writes_back_what_it_reads, Are);
symmetry!(dlg_writes_back_what_it_reads, Dlg);
symmetry!(fac_writes_back_what_it_reads, Fac);
symmetry!(git_writes_back_what_it_reads, Git);
symmetry!(ifo_writes_back_what_it_reads, Ifo);
symmetry!(utc_writes_back_what_it_reads, Utc);
symmetry!(utd_writes_back_what_it_reads, Utd);
symmetry!(ute_writes_back_what_it_reads, Ute);
symmetry!(uti_writes_back_what_it_reads, Uti);
symmetry!(utm_writes_back_what_it_reads, Utm);
symmetry!(utp_writes_back_what_it_reads, Utp);
symmetry!(uts_writes_back_what_it_reads, Uts);
symmetry!(utt_writes_back_what_it_reads, Utt);
symmetry!(utw_writes_back_what_it_reads, Utw);
