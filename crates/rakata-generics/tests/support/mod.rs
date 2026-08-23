//! Builds a GFF carrying every field a view's schema declares.
//!
//! Shared by the guards that need a fully-populated file rather than a
//! fixture: one checks that a view writes back everything it read, the other
//! that everything a view writes is declared in its schema. Both need lists
//! to actually have elements, which a default-constructed value cannot give
//! them.

use rakata_formats::gff_schema::{FieldConstraint, FieldSchema, GffType};
use rakata_formats::schema::{Constraint as ModelConstraint, Field as ModelField, Shape};
use rakata_formats::{Gff, GffLocalizedString, GffLocalizedSubstring, GffStruct, GffValue};

use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::GffLabel;

/// Hands out a different value for every field, so a view that crosses two
/// labels of the same type fails here rather than passing by coincidence.
pub struct Distinct(u32);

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
pub fn populate(schema: &[Described], values: &mut Distinct) -> GffStruct {
    let mut structure = GffStruct::new(0);
    for field in schema {
        structure.push_field(GffLabel::from_static(field.label), value_for(field, values));
    }
    structure
}

/// One field as the generator needs it: a label, a width, a range to stay
/// inside, and whatever a container holds.
///
/// Both schema vocabularies convert into this, so one walk drives views on
/// either side of the rebuild. It goes when the old vocabulary does.
pub struct Described {
    label: &'static str,
    expected_type: GffType,
    constraint: Option<FieldConstraint>,
    children: Vec<Described>,
}

/// Describes a schema still written as [`FieldSchema`].
pub fn describe_legacy(schema: &'static [FieldSchema]) -> Vec<Described> {
    schema
        .iter()
        .map(|field| Described {
            label: field.label,
            expected_type: field.expected_type,
            constraint: field.constraint.clone(),
            children: field.children.map(describe_legacy).unwrap_or_default(),
        })
        .collect()
}

/// Describes a container's parts, which is a sequence so a shared part can be
/// referenced rather than copied.
pub fn describe_parts(parts: &'static [&'static [ModelField]]) -> Vec<Described> {
    parts.iter().flat_map(|part| describe_model(part)).collect()
}

/// Describes a schema written as [`rakata_formats::schema::Field`].
///
/// A split's arms join the element schema, because an element carrying only
/// the shared fields exercises the shape rather than the format.
pub fn describe_model(schema: &'static [ModelField]) -> Vec<Described> {
    schema
        .iter()
        .map(|field| {
            let (expected_type, children) = match field.shape {
                Shape::Scalar(ty) => (ty, Vec::new()),
                Shape::Struct { fields } => (GffType::Struct, describe_parts(fields)),
                Shape::List { element, split, .. } => {
                    let mut children = describe_parts(element);
                    if let Some(split) = split {
                        children.extend(describe_parts(split.when_set));
                        children.extend(describe_parts(split.when_clear));
                    }
                    (GffType::List, children)
                }
            };
            Described {
                label: field.label.as_str(),
                expected_type,
                constraint: field.constraint.map(|c| match c {
                    ModelConstraint::RangeInt(min, max) => FieldConstraint::RangeInt(min, max),
                    ModelConstraint::RangeFloat(min, max) => FieldConstraint::RangeFloat(min, max),
                }),
                children,
            }
        })
        .collect()
}

fn value_for(field: &Described, values: &mut Distinct) -> GffValue {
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
        GffType::Struct => GffValue::Struct(Box::new(populate(&field.children, values))),
        // Two elements rather than one: a writer that drops all but the first,
        // or one that loses element order, shows up only with more than one.
        GffType::List if field.children.is_empty() => GffValue::List(Vec::new()),
        GffType::List => GffValue::List(
            (0..2)
                .map(|index| {
                    let mut element = populate(&field.children, values);
                    element.struct_id = index;
                    element
                })
                .collect(),
        ),
    }
}

/// Labels of the fields that select between two readings of one schema.
///
/// A view whose schema declares one of these is read two different ways
/// depending on its value, so a single populated file exercises half of it.
/// `UseTemplates` is the only one so far; `Mod_IsSaveGame` is the next
/// candidate if `Ifo` grows a saved form.
const DISPATCH_FLAGS: &[&str] = &["UseTemplates"];

/// Every reading of a fully-populated file, labelled by the branch it selects.
///
/// One entry for a view with no fork. `Git` yields two, one per side of
/// `UseTemplates`.
///
/// The branching lives here rather than in each caller because leaving it to
/// callers does not work. `populate` fills each field with a distinct value,
/// so a `BYTE` dispatch flag arrives as an arbitrary non-zero and the whole
/// file reads as one branch, with the other never constructed and nothing
/// about the run looking wrong. Three guards were written against the
/// single-file helper and all three inherited that, including one written
/// after the first two were found and fixed. A remedy each caller has to
/// remember is a remedy that gets forgotten, so the type no longer offers a
/// single file to forget it with.
///
/// Every view accepts the generic `GFF ` magic alongside its own.
pub fn populated_variants(schema: &[Described]) -> Vec<(String, Gff)> {
    let mut values = Distinct(0);
    let mut root = populate(schema, &mut values);
    root.struct_id = -1;

    let Some(flag) = DISPATCH_FLAGS
        .iter()
        .find(|label| schema.iter().any(|field| field.label == **label))
    else {
        return vec![(String::new(), Gff::new(*b"GFF ", root))];
    };

    [0u8, 1]
        .into_iter()
        .map(|value| {
            let mut branch = root.clone();
            branch.fields.retain(|field| field.label != *flag);
            branch.push_field(GffLabel::from_static(flag), GffValue::UInt8(value));
            (format!("{flag}={value}"), Gff::new(*b"GFF ", branch))
        })
        .collect()
}
