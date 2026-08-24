use super::*;
use crate::gff_label;
use rakata_core::ResRef;

/// A newtype the schema types have never heard of, added here rather than
/// beside them, which is the property the delegation exists for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ObjectId(u32);

impl GffScalar for ObjectId {
    const GFF_TYPE: GffType = GffType::UInt32;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        u32::from_gff_value(value).map(ObjectId)
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::UInt32(self.0)
    }
}

const CHILD: [Field; 1] = [Field {
    label: gff_label!("Stolen"),
    shape: Shape::Scalar(<u8 as GffScalar>::GFF_TYPE),
    life: Life::Unexamined,
    absent: Absent::Silent(
        Silence::Unexamined,
        Substitute::TypeDefault(Produced::new(|| <u8 as GffScalar>::to_gff_value(0))),
    ),
    required: false,
    constraint: None,
    omission: None,
    modelled: true,
}];

/// Exercises every shape and both `Absent` arms, in a `const`, which is what
/// route C had to keep: a child schema stays namable from its parent without
/// indirection.
const SCHEMA: [Field; 4] = [
    Field {
        label: gff_label!("Charges"),
        shape: Shape::Scalar(<u8 as GffScalar>::GFF_TYPE),
        life: Life::Live,
        absent: Absent::Resolves(
            Resolution::Stamped,
            Produced::new(|| <u8 as GffScalar>::to_gff_value(50)),
            Taken::Same,
        ),
        required: false,
        constraint: Some(Constraint::RangeInt(0, 255)),
        omission: Some(Omission {
            when: OmitWhen::AuditedConstant,
            files: 1057,
        }),
        modelled: true,
    },
    // Heap-owning, so no const value could hold it. This is the case the
    // function pointer exists for.
    Field {
        label: gff_label!("Comment"),
        shape: Shape::Scalar(<String as GffScalar>::GFF_TYPE),
        life: Life::ReadOnlyDead("the toolset writes it and no loader reads it back"),
        absent: Absent::Silent(
            Silence::NotAConstant,
            Substitute::Ours(Produced::new(|| {
                <String as GffScalar>::to_gff_value(String::new())
            })),
        ),
        required: false,
        constraint: None,
        omission: None,
        modelled: true,
    },
    // A newtype, named only as an annotation.
    Field {
        label: gff_label!("CreatorId"),
        shape: Shape::Scalar(<ObjectId as GffScalar>::GFF_TYPE),
        life: Life::Live,
        absent: Absent::Resolves(
            Resolution::Constructed,
            Produced::new(|| <ObjectId as GffScalar>::to_gff_value(ObjectId(0x7F00_0000))),
            Taken::Same,
        ),
        required: false,
        constraint: None,
        omission: None,
        modelled: true,
    },
    Field {
        label: gff_label!("Creature List"),
        shape: Shape::List {
            element: &[&CHILD],
            element_id: ElementId::Fixed(4),
            split: Some(Split {
                selector: gff_label!("UseTemplates"),
                when_set: &[&CHILD],
                when_clear: &[&CHILD],
            }),
        },
        life: Life::Live,
        absent: Absent::Silent(
            Silence::NotAConstant,
            Substitute::TypeDefault(Produced::new(|| GffValue::List(Vec::new()))),
        ),
        required: false,
        constraint: None,
        omission: None,
        modelled: true,
    },
];

#[test]
fn a_schema_holding_heap_values_is_still_a_const() {
    assert_eq!(SCHEMA.len(), 4);
    let Absent::Silent(_, Substitute::Ours(make)) = SCHEMA[1].absent else {
        panic!("Comment declares a substitute");
    };
    assert_eq!(make.get(), GffValue::String(String::new()));
}

#[test]
fn a_resolved_value_leaves_no_room_for_a_substitute() {
    // Not an assertion about behaviour: `Absent::Resolves` has no substitute
    // field, so an entry claiming both cannot be written at all.
    let Absent::Resolves(kind, value, taken) = SCHEMA[0].absent else {
        panic!("Charges resolves");
    };
    assert_eq!(kind, Resolution::Stamped);
    assert_eq!(value.get(), GffValue::UInt8(50));
    assert_eq!(taken, Taken::Same);
}

#[test]
fn the_gff_type_comes_from_the_field_type() {
    assert_eq!(SCHEMA[0].shape, Shape::Scalar(GffType::UInt8));
    assert_eq!(SCHEMA[2].shape, Shape::Scalar(GffType::UInt32));
}

#[test]
fn a_split_is_an_addition_to_a_list_not_a_kind_of_list() {
    let Shape::List { element, split, .. } = SCHEMA[3].shape else {
        panic!("Creature List is a list");
    };
    // The shared fields are the element schema, declared once, rather than
    // restated in each arm.
    assert_eq!(element.len(), 1);
    let split = split.expect("Creature List declares a split");
    assert_eq!(split.selector.as_str(), "UseTemplates");
}

#[test]
fn a_scalar_accepts_the_widths_its_readers_tolerate() {
    // The engine writes one encoding and tolerates several. Reading the wider
    // ones is what lets us inspect files it merely accepts.
    assert_eq!(u8::from_gff_value(&GffValue::Int32(50)), Some(50));
    assert_eq!(u8::from_gff_value(&GffValue::UInt16(50)), Some(50));
    assert_eq!(u8::from_gff_value(&GffValue::Int8(50)), Some(50));
    assert_eq!(u8::from_gff_value(&GffValue::Int32(-1)), None);
    assert_eq!(50_u8.to_gff_value(), GffValue::UInt8(50));

    // A wider float is the same field written wide, so refusing it would read
    // as the field being absent.
    assert_eq!(f32::from_gff_value(&GffValue::Double(0.5)), Some(0.5));
    assert_eq!(0.5_f32.to_gff_value(), GffValue::Single(0.5));
}

#[test]
fn a_bool_reads_both_widths_the_corpus_carries() {
    assert_eq!(bool::from_gff_value(&GffValue::UInt8(1)), Some(true));
    assert_eq!(bool::from_gff_value(&GffValue::UInt16(1)), Some(true));
    assert_eq!(bool::from_gff_value(&GffValue::Int8(1)), Some(true));
    assert_eq!(bool::from_gff_value(&GffValue::UInt32(0)), Some(false));
    assert_eq!(true.to_gff_value(), GffValue::UInt8(1));
}

#[test]
fn a_resref_round_trips_through_the_trait() {
    let resref = ResRef::new("g_a_class4001").expect("literal fits a resref");
    assert_eq!(
        ResRef::from_gff_value(&GffValue::ResRef(resref)),
        Some(resref)
    );
}

/// `Debug` is how the extraction records a value, so an address here would put
/// addresses in the audit file rather than the entries.
#[test]
fn debug_prints_the_value_rather_than_the_pointer() {
    let rendered = format!("{:?}", SCHEMA[0].absent);
    assert!(
        rendered.contains("UInt8(50)"),
        "expected the produced value, got {rendered}"
    );
    assert!(
        !rendered.contains("0x"),
        "an address leaked into {rendered}"
    );
}

/// Two producers with the same body are one pointer under optimisation and two
/// without it, so comparing pointers would answer differently per profile.
#[test]
fn equality_compares_the_values_not_the_pointers() {
    let left = Produced::new(|| GffValue::UInt8(0));
    let right = Produced::new(|| GffValue::UInt8(0));
    let other = Produced::new(|| GffValue::UInt8(1));
    assert_eq!(left, right);
    assert_ne!(left, other);
}
