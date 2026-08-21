//! Carries each of the derive's cases to the arm that handles it.
//!
//! A probe rather than a round-trip test: it asserts the generated code says
//! what the declaration said, which is the property the deleted guards used to
//! check by comparing two hand-written descriptions.

use rakata_core::ResRef;
use rakata_formats::schema::{Absent, HasSchema, Life, Resolution, Silence, Substitute};
use rakata_formats::{gff_label, GffModel, GffStruct, GffValue};

/// A newtype the derive has never heard of, declared here rather than beside
/// the derive, which is the property that stops a type table coming back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct ObjectId(u32);

impl rakata_formats::schema::GffScalar for ObjectId {
    const GFF_TYPE: rakata_formats::schema::GffType = rakata_formats::schema::GffType::UInt32;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        u32::from_gff_value(value).map(ObjectId)
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::UInt32(self.0)
    }
}

#[derive(Debug, Clone, PartialEq, GffModel)]
struct Probe {
    /// A literal the engine stamps, so the reader and `Default` both take it.
    #[gff(Charges, live, stamped = 50)]
    charges: u8,

    /// Carried over from the object's own constructed value.
    #[gff(CreatorId, live, constructed = ObjectId(0x7F00_0000))]
    creator_id: ObjectId,

    /// The engine names no value and we invent one, which the entry records
    /// rather than the reader hiding it in an `unwrap_or`.
    #[gff(Far_Clip, unexamined = 100.0)]
    far_clip: f32,

    /// The engine names no value and neither do we, so the type decides.
    #[gff(
        Comment,
        read_only_dead = "the toolset writes it and no loader reads it back"
    )]
    comment: String,

    /// A label that is not a Rust identifier.
    #[gff("Repos_Posy", unanswered)]
    repos_pos_y: u16,

    /// Absence aborts the containing structure.
    #[gff(TemplateResRef, live, required, unexamined)]
    template_resref: ResRef,

    /// No `#[gff]`, so the derive leaves it alone entirely.
    not_a_gff_field: bool,
}

#[test]
fn every_declared_field_reaches_the_schema_and_nothing_else_does() {
    assert_eq!(Probe::SCHEMA.len(), 6, "the undeclared member stays out");
    assert_eq!(Probe::schema().len(), 6);
    let labels: Vec<&str> = Probe::SCHEMA.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Charges",
            "CreatorId",
            "Far_Clip",
            "Comment",
            "Repos_Posy",
            "TemplateResRef"
        ]
    );
}

#[test]
fn default_is_what_a_file_omitting_every_label_loads_to() {
    let value = Probe::default();
    assert_eq!(value.charges, 50);
    assert_eq!(value.creator_id, ObjectId(0x7F00_0000));
    assert_eq!(value.far_clip, 100.0);
    assert_eq!(value.comment, String::new());
    assert_eq!(value.repos_pos_y, 0);
}

#[test]
fn reading_an_empty_struct_agrees_with_default() {
    // The same question asked twice: a `Default` value and an omitted-label
    // read both come from the entry, so they cannot drift.
    let empty = GffStruct::new(-1);
    assert_eq!(Probe::read_declared(&empty), Probe::default());
}

#[test]
fn a_present_value_wins_over_the_entry() {
    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("Charges"), GffValue::UInt8(7));
    // Tolerated width: the engine writes UInt16 here and we accept a wider one.
    root.push_field(gff_label!("Repos_Posy"), GffValue::UInt32(3));
    let read = Probe::read_declared(&root);
    assert_eq!(read.charges, 7);
    assert_eq!(read.repos_pos_y, 3);
}

#[test]
fn the_writer_emits_the_canonical_width() {
    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert_eq!(root.field("Charges"), Some(&GffValue::UInt8(50)));
    assert_eq!(
        root.field("CreatorId"),
        Some(&GffValue::UInt32(0x7F00_0000))
    );
    assert_eq!(root.field("Repos_Posy"), Some(&GffValue::UInt16(0)));
    assert!(root.field("not_a_gff_field").is_none());
}

#[test]
fn each_axis_lands_on_the_entry_it_was_declared_with() {
    let by = |label: &str| {
        Probe::SCHEMA
            .iter()
            .find(|f| f.label.as_str() == label)
            .expect("declared")
    };
    assert!(matches!(by("Charges").life, Life::Live));
    assert!(matches!(by("Comment").life, Life::ReadOnlyDead(_)));
    assert!(matches!(by("Far_Clip").life, Life::Unexamined));
    assert!(by("TemplateResRef").required);
    assert!(!by("Charges").required);

    assert!(matches!(
        by("Charges").absent,
        Absent::Resolves(Resolution::Stamped, _)
    ));
    assert!(matches!(
        by("CreatorId").absent,
        Absent::Resolves(Resolution::Constructed, _)
    ));
    assert!(matches!(
        by("Far_Clip").absent,
        Absent::Silent(Silence::Unexamined, Substitute::Ours(_))
    ));
    assert!(matches!(
        by("Comment").absent,
        Absent::Silent(Silence::Unexamined, Substitute::TypeDefault)
    ));
    assert!(matches!(
        by("Repos_Posy").absent,
        Absent::Silent(Silence::Unanswered, Substitute::TypeDefault)
    ));
}

#[test]
fn the_entry_records_the_value_the_reader_invents() {
    let far = Probe::SCHEMA
        .iter()
        .find(|f| f.label.as_str() == "Far_Clip")
        .expect("declared");
    let Absent::Silent(_, Substitute::Ours(value)) = far.absent else {
        panic!("Far_Clip declares a substitute");
    };
    assert_eq!(value.get(), GffValue::Single(100.0));
}
