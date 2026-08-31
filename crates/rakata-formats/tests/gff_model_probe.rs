//! Carries each of the derive's cases to the arm that handles it.
//!
//! A probe rather than a round-trip test: it asserts the generated code says
//! what the declaration said, which is the property the deleted guards used to
//! check by comparing two hand-written descriptions.
//!
//! Two of the derive's cases are absent because they are compile errors: a
//! type flattening something that itself flattens, and a list element carrying
//! an extra where either side flattens. Both are `const` assertions in the
//! generated output, so a case reaching one never links.

use rakata_core::{ResRef, StrRef};
use rakata_formats::schema::{
    gff_value_type, Absent, Field, GffScalar, GffType, HasSchema, Life, OmitWhen, Resolution,
    Shape, Silence, Substitute, Taken,
};
use rakata_formats::GffLocalizedString;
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

/// A list element, carrying the newtype the derive has never heard of, so the
/// delegation is exercised one level down rather than only at the root.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct Entry {
    #[gff(ObjectId, live, stamped = ObjectId(7))]
    object_id: ObjectId,
    #[gff(Dropable, live, stamped = false)]
    dropable: bool,
}

/// A second spelling of a field that already has a member, and a resolved
/// value no consumer has asked for. Both are established facts with nowhere
/// to live, and leaving them out would make an unrecognised-field check fire
/// on files that are correct.
/// An element with one hand-written read half. The derive supplies no
/// `read_element` for it, so the view says how an element is assembled and
/// every generated list of it picks that up.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct HatchEntry {
    #[gff(Repos_Posy, live, stamped = 0, manual_read)]
    grid_y: u16,
    #[gff(Infinite, live, stamped = false)]
    infinite: bool,
}

impl HatchEntry {
    /// The canonical spelling has an alternate the write never emits, so the
    /// read is a chain and the write is an ordinary upsert.
    fn read_element(structure: &GffStruct) -> Self {
        let mut entry = Self::read_declared(structure);
        if let Some(found) = structure
            .field("Repos_Posy")
            .or_else(|| structure.field("Repos_PosY"))
        {
            entry.grid_y = u16::from_gff_value(found).unwrap_or(entry.grid_y);
        }
        entry
    }
}

/// The base set an engine loader reads before its caller reads anything of
/// its own, which is what a flattened member stands for.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct BaseScripts {
    #[gff(OnCreate, live, unexamined)]
    on_create: ResRef,
}

/// Flattens the base and adds to it, so its schema is two parts and the
/// flattened labels sit at this struct's own level.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct FullScripts {
    #[gff(flatten = BaseScripts)]
    base: BaseScripts,
    #[gff(OnDamage, live, unexamined)]
    on_damage: ResRef,
}

/// A flattened block the file carries all of or none of. Its four labels sit
/// at the parent's level like any flatten, but whether the parent holds one at
/// all is a presence rule no attribute states, so the parent hatches both
/// halves and the declarations still live here.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct Targeting {
    #[gff(Sensing_Radius, live, unexamined)]
    sensing_radius: f32,
    #[gff(Inaccuracy, live, unexamined)]
    inaccuracy: f32,
}

impl Targeting {
    /// Present only when the file carries every label, because a partial set
    /// is one the engine drops rather than one it fills in.
    fn read_group(structure: &GffStruct) -> Option<Self> {
        let carried = ["Sensing_Radius", "Inaccuracy"]
            .iter()
            .all(|label| structure.field(label).is_some());
        carried.then(|| Self::read_declared(structure))
    }
}

/// A modelled child struct holding a child that flattens, which is the case a
/// container pointing at a child's `SCHEMA` rather than its `PARTS` loses
/// without anything reporting it.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct Vehicle {
    #[gff(Scripts, nested = FullScripts, unexamined)]
    scripts: FullScripts,
    #[gff(Track, live, unexamined)]
    track: ResRef,
    #[gff(flatten = Targeting, manual_read, manual_write)]
    targeting: Option<Targeting>,
}

impl Vehicle {
    /// Both halves of the group are the view's, so the derive supplies
    /// neither and this is where a list or a parent reaches it.
    fn read_element(structure: &GffStruct) -> Self {
        Self {
            targeting: Targeting::read_group(structure),
            ..Self::read_declared(structure)
        }
    }

    fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        if let Some(targeting) = &self.targeting {
            targeting.write_element(structure);
        }
    }
}

/// What every element of a split list carries, whichever form it takes.
///
/// The measured shape: a GIT object entry is a placement, plus either a
/// pointer to a blueprint or the object serialized whole. The placement is
/// the element; the two arms are what fills in the rest.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct Placement {
    #[gff(XPosition, live, stamped = 0.0)]
    x: f32,
    #[gff(YPosition, live, stamped = 0.0)]
    y: f32,
}

/// The templated arm, which is one label in every list that has one.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
struct Templated {
    /// The element the list declares, held rather than flattened so it is one
    /// declaration reached from the element rather than one per arm.
    placement: Placement,
    #[gff(TemplateResRef, live, required, unexamined)]
    template_resref: ResRef,
}

/// The saved arm, which is the object written out whole.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
struct Saved {
    placement: Placement,
    #[gff(Tag, live, unexamined)]
    tag: String,
    #[gff(ObjectId, live, stamped = ObjectId(0x7F00_0000))]
    object_id: ObjectId,
}

/// What one list's elements carry beyond the element type's own declarations.
/// Referenced for its schema; nothing here reads or writes it.
#[derive(Debug, Clone, PartialEq, GffModel)]
struct LinkExtra {
    #[gff(DisplayInactive, live, unexamined)]
    display_inactive: bool,
}

#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(Repos_PosY, wire = u16, read_only_dead = "an older tool's grid coordinate")]
// Containers the view declares without modelling what they hold. Leaving them
// out would make an unrecognised-field check fire on files that are correct.
#[gff_entry(SWVarTable, container = nested, not_a_constant)]
#[gff_entry(VarTable, container = list, not_a_constant)]
#[gff_entry(ObjectId, wire = u32, stamped = 0x7F00_0000)]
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

    /// A `bool` the file holds as a `UInt16`, which is the one category the
    /// field's own Rust type cannot settle.
    #[gff(FactionGlobal, live, stamped = true, wire = u16)]
    faction_global: bool,

    /// The value is the field type's own default, which three quarters of
    /// them are, so it is not written out.
    #[gff(Bearing, live, constructed)]
    bearing: f32,

    /// Left out when it matches the sibling it chains off, which is a test
    /// one entry cannot answer, so the writer's fail-safe is to write it.
    #[gff(MaxCharges, live, not_a_constant, omit = matches("Charges", 993))]
    max_charges: u8,

    /// Present on some entries and not others, so the model holds the
    /// absence itself rather than standing in for it.
    #[gff(Useable, live, not_a_constant, optional = bool)]
    useable: Option<bool>,

    /// Optional in the model, and the engine still stamps a value: the two
    /// are facts about different actors and neither displaces the other.
    #[gff(UsesPerDay, live, stamped, optional = u8)]
    uses_per_day: Option<u8>,

    /// Our reader works this out from a sibling, which the schema records
    /// without modelling how.
    #[gff(ModelVariation, live, not_a_constant, from_siblings, manual_read)]
    model_variation: u8,

    /// The engine clamps a read value into these bounds.
    #[gff(Reflex, live, stamped = 0, range_int = (0, 100))]
    reflex: u8,

    /// The engine's own writer leaves this out at the value it stamps, and
    /// the row carries the population that was searched.
    #[gff(XPosition, live, stamped = 0.0, omit = audited_constant(2058))]
    x_position: f32,

    /// Declares no omission, so it is written whatever it holds. Same type and
    /// same stamped value as the field above, so the two differ in the one
    /// axis under test.
    #[gff(YPosition, live, stamped = 0.0)]
    y_position: f32,

    /// The write is hand-written on the view. The entry, the read and
    /// `Default` are still generated.
    #[gff(ZOrientation, live, not_a_constant, manual_write)]
    z_orientation: f32,

    /// The read is hand-written on the view. The entry, the write and
    /// `Default` are still generated, and the member arrives at the entry's
    /// own answer for the view to overwrite.
    #[gff(TransitionDestin, unexamined = 7, manual_read)]
    transition: u16,

    /// The id is data the engine reads off the element header, so both halves
    /// are the view's and the entry says the id means something. The derive
    /// refuses this declaration without them, because a generated writer has
    /// nowhere to take the id from and emits zero.
    #[gff(
        Equip_ItemList,
        live,
        unexamined,
        list = Entry,
        element_id = meaningful,
        manual_read,
        manual_write
    )]
    equipment: Vec<Entry>,

    /// Every element carries the same struct id.
    #[gff(ItemList, live, not_a_constant, list = Entry, element_id = 3)]
    items: Vec<Entry>,

    /// An element's id is its index, which no constant can express, and the
    /// engine's own writer leaves the label out when there are none.
    #[gff(FactionList, live, unexamined, list = Entry, element_id = positional, omit = empty(133))]
    factions: Vec<Entry>,

    /// A generated list whose element carries a hatch.
    #[gff(RepList, live, not_a_constant, list = HatchEntry, element_id = positional)]
    reputations: Vec<HatchEntry>,

    /// A list whose elements carry one declaration the element type does not
    /// own, which is how two lists of one element type differ by a label
    /// without either copying the rest.
    #[gff(
        RepliesList,
        live,
        unexamined,
        list = Entry,
        element_extra = LinkExtra,
        element_id = positional
    )]
    replies: Vec<Entry>,

    /// A list whose elements take one of two forms, chosen at run time from
    /// a sibling of the list rather than from anything on an element.
    #[gff(
        "Creature List",
        live,
        unexamined,
        list = Placement,
        split = UseTemplates(Templated, Saved),
        element_id = 4,
        manual_read,
        manual_write
    )]
    creatures: Vec<Placement>,

    /// A modelled child struct.
    #[gff(Player, nested = Vehicle, unexamined)]
    player: Vehicle,

    /// A modelled child struct the file need not carry, so the member holds
    /// the absence rather than standing in for it.
    #[gff(Mouse, nested = Vehicle, optional, not_a_constant)]
    mouse: Option<Vehicle>,

    /// No `#[gff]`, so the derive leaves it alone entirely.
    not_a_gff_field: bool,
}

#[test]
fn every_declared_field_reaches_the_schema_and_nothing_else_does() {
    assert_eq!(Probe::SCHEMA.len(), 29, "the undeclared member stays out");
    assert_eq!(Probe::schema().len(), 29);
    let labels: Vec<&str> = Probe::SCHEMA.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Charges",
            "CreatorId",
            "Far_Clip",
            "Comment",
            "Repos_Posy",
            "TemplateResRef",
            "FactionGlobal",
            "Bearing",
            "MaxCharges",
            "Useable",
            "UsesPerDay",
            "ModelVariation",
            "Reflex",
            "XPosition",
            "YPosition",
            "ZOrientation",
            "TransitionDestin",
            "Equip_ItemList",
            "ItemList",
            "FactionList",
            "RepList",
            "RepliesList",
            "Creature List",
            "Player",
            "Mouse",
            "Repos_PosY",
            "SWVarTable",
            "VarTable",
            "ObjectId"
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
        Absent::Resolves(Resolution::Stamped, _, Taken::Same)
    ));
    assert!(matches!(
        by("CreatorId").absent,
        Absent::Resolves(Resolution::Constructed, _, Taken::Same)
    ));
    assert!(matches!(
        by("Far_Clip").absent,
        Absent::Silent(Silence::Unexamined, Substitute::Ours(_))
    ));
    // A type default carries the value the type produced, so the cell a
    // consumer renders says what our reader hands back rather than that some
    // type decided it.
    let Absent::Silent(Silence::Unexamined, Substitute::TypeDefault(empty)) = by("Comment").absent
    else {
        panic!("Comment falls back to its type");
    };
    assert_eq!(empty.get(), GffValue::String(String::new()));
    let Absent::Silent(Silence::Unanswered, Substitute::TypeDefault(zero)) =
        by("Repos_Posy").absent
    else {
        panic!("Repos_Posy falls back to its type");
    };
    assert_eq!(zero.get(), GffValue::UInt16(0));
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

#[test]
fn an_omission_carries_the_population_it_was_measured_against() {
    let omission = entry("XPosition")
        .omission
        .expect("XPosition declares an omission");
    assert_eq!(omission.when, OmitWhen::AuditedConstant);
    assert_eq!(omission.files, 2058);
    assert!(
        entry("YPosition").omission.is_none(),
        "YPosition declares none"
    );
}

#[test]
fn the_writer_omits_only_where_the_entry_says_it_may() {
    // At the stamped value both fields hold the same number, so the only
    // thing separating them is the opt-in.
    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert!(
        root.field("XPosition").is_none(),
        "opted in, at the default"
    );
    assert_eq!(root.field("YPosition"), Some(&GffValue::Single(0.0)));

    // And the opt-in stops applying the moment the value moves.
    let mut root = GffStruct::new(-1);
    Probe {
        x_position: 1.5,
        ..Probe::default()
    }
    .write_declared(&mut root);
    assert_eq!(root.field("XPosition"), Some(&GffValue::Single(1.5)));
}

#[test]
fn a_hand_written_write_still_gets_an_entry_a_read_and_a_default() {
    assert!(entry("ZOrientation").omission.is_none());

    let mut source = GffStruct::new(-1);
    source.push_field(gff_label!("ZOrientation"), GffValue::Single(0.25));
    assert_eq!(Probe::read_declared(&source).z_orientation, 0.25);
    assert_eq!(Probe::default().z_orientation, 0.0);

    let mut root = GffStruct::new(-1);
    Probe {
        z_orientation: 0.25,
        ..Probe::default()
    }
    .write_declared(&mut root);
    assert!(
        root.field("ZOrientation").is_none(),
        "the view writes this one, not the derive"
    );
}

/// The entry for a label, so a probe naming a missing one fails loudly rather
/// than passing over nothing.
fn entry(label: &str) -> &'static rakata_formats::schema::Field {
    Probe::schema()
        .iter()
        .find(|field| field.label.as_str() == label)
        .unwrap_or_else(|| panic!("{label} is not in the probe's schema"))
}

#[test]
fn a_declared_range_reaches_the_entry() {
    assert_eq!(
        entry("Reflex").constraint,
        Some(rakata_formats::schema::Constraint::RangeInt(0, 100))
    );
    assert!(
        entry("Charges").constraint.is_none(),
        "Charges declares no range"
    );
}

#[test]
fn a_hand_written_read_still_gets_an_entry_a_write_and_a_default() {
    let mut source = GffStruct::new(-1);
    source.push_field(gff_label!("TransitionDestin"), GffValue::UInt16(3));
    assert_eq!(
        Probe::read_declared(&source).transition,
        7,
        "the derive leaves this one to the view"
    );
    assert_eq!(Probe::default().transition, 7);

    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert_eq!(root.field("TransitionDestin"), Some(&GffValue::UInt16(7)));
}

#[test]
fn a_declared_wire_type_moves_the_entry_and_the_write() {
    assert_eq!(
        entry("FactionGlobal").shape,
        rakata_formats::schema::Shape::Scalar(rakata_formats::schema::GffType::UInt16),
        "the file holds it wide"
    );

    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert_eq!(root.field("FactionGlobal"), Some(&GffValue::UInt16(1)));

    // The read is unchanged: tolerating the wider encoding is what the type
    // already states, so only the emitted one was a choice.
    let mut source = GffStruct::new(-1);
    source.push_field(gff_label!("FactionGlobal"), GffValue::UInt16(0));
    assert!(!Probe::read_declared(&source).faction_global);
}

#[test]
fn a_list_carries_its_element_schema_and_its_id_rule() {
    use rakata_formats::schema::{ElementId, Shape};

    let Shape::List {
        element,
        element_id,
        split,
    } = entry("ItemList").shape
    else {
        panic!("ItemList is a list");
    };
    // One part, since `Entry` flattens nothing.
    assert_eq!(element.len(), 1);
    assert_eq!(element[0].len(), 2, "the element's own declarations");
    assert_eq!(element[0][0].shape, Shape::Scalar(GffType::UInt32));
    assert_eq!(element_id, ElementId::Fixed(3));
    assert!(split.is_none());

    let Shape::List { element_id, .. } = entry("FactionList").shape else {
        panic!("FactionList is a list");
    };
    assert_eq!(element_id, ElementId::Positional);
}

#[test]
fn a_list_round_trips_through_its_elements() {
    let value = Probe {
        items: vec![
            Entry {
                object_id: ObjectId(11),
                dropable: true,
            },
            Entry {
                object_id: ObjectId(12),
                dropable: false,
            },
        ],
        factions: vec![Entry {
            object_id: ObjectId(13),
            dropable: true,
        }],
        ..Probe::default()
    };

    let mut root = GffStruct::new(-1);
    value.write_declared(&mut root);

    // A fixed id lands on every element; a positional one counts.
    let Some(GffValue::List(items)) = root.field("ItemList") else {
        panic!("ItemList was written");
    };
    assert_eq!(
        items.iter().map(|item| item.struct_id).collect::<Vec<_>>(),
        [3, 3]
    );
    let Some(GffValue::List(factions)) = root.field("FactionList") else {
        panic!("FactionList was written");
    };
    assert_eq!(factions[0].struct_id, 0);

    let back = Probe::read_declared(&root);
    assert_eq!(back.items, value.items);
    assert_eq!(back.factions, value.factions);
}

#[test]
fn an_empty_list_is_left_out_only_where_the_entry_says_so() {
    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert!(root.field("FactionList").is_none(), "opted in, and empty");
    assert_eq!(
        root.field("ItemList"),
        Some(&GffValue::List(Vec::new())),
        "declares no omission, so it is written empty"
    );
}

#[test]
fn a_mistyped_list_reads_as_absent() {
    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("ItemList"), GffValue::UInt32(3));
    assert!(Probe::read_declared(&root).items.is_empty());
}

#[test]
fn an_entry_with_no_member_reaches_the_schema_and_nothing_else() {
    assert_eq!(
        entry("Repos_PosY").shape,
        rakata_formats::schema::Shape::Scalar(GffType::UInt16),
        "the type comes from the declaration, since there is no member to take it from"
    );
    assert_eq!(
        entry("ObjectId").absent,
        Absent::Resolves(
            Resolution::Stamped,
            rakata_formats::schema::Produced::new(|| GffValue::UInt32(0x7F00_0000)),
            Taken::Same
        )
    );

    // Neither is written, and neither is read into anything.
    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert!(root.field("Repos_PosY").is_none());
    assert!(root.field("ObjectId").is_none());
}

/// The entries land after the declared fields, so a field's index into the
/// schema is its declaration order and the writer's omission lookups hold.
#[test]
fn an_entry_with_no_member_does_not_move_a_declared_one() {
    let labels: Vec<&str> = Probe::SCHEMA.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(labels[0], "Charges");
    assert_eq!(labels[Probe::SCHEMA.len() - 4], "Repos_PosY");
}

/// One unusual half must not cost the whole element codec, and then the whole
/// list's, which is the field-level split's defect one level up.
#[test]
fn a_list_element_with_a_hatch_still_reads_through_the_generated_list() {
    // Only the alternate spelling, which the generated read never looks at.
    let mut element = GffStruct::new(0);
    element.push_field(gff_label!("Repos_PosY"), GffValue::UInt16(9));
    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("RepList"), GffValue::List(vec![element]));

    let read = Probe::read_declared(&root);
    assert_eq!(
        read.reputations[0].grid_y, 9,
        "the view's own element read has to be the one the list calls"
    );
    assert!(
        !read.reputations[0].infinite,
        "and the rest still generates"
    );

    // The write half is mechanical here, so the derive supplies it.
    let mut out = GffStruct::new(-1);
    read.write_declared(&mut out);
    let Some(GffValue::List(items)) = out.field("RepList") else {
        panic!("RepList was written");
    };
    assert_eq!(items[0].field("Infinite"), Some(&GffValue::UInt8(0)));
}

/// A value spelled out means somebody established a specific number, so the
/// ordinary case has to be the one that says nothing.
#[test]
fn an_unwritten_resolved_value_is_the_field_types_own_default() {
    let Absent::Resolves(Resolution::Constructed, value, _) = entry("Bearing").absent else {
        panic!("Bearing resolves");
    };
    assert_eq!(value.get(), GffValue::Single(0.0));
    assert_eq!(Probe::default().bearing, 0.0);
}

#[test]
fn a_sibling_keyed_omission_names_the_sibling_and_still_writes() {
    let omission = entry("MaxCharges").omission.expect("declared");
    assert_eq!(omission.files, 993);
    let OmitWhen::Matches(sibling) = omission.when else {
        panic!("MaxCharges chains off a sibling");
    };
    assert_eq!(sibling.as_str(), "Charges");

    // One entry cannot resolve a sibling, so the fail-safe is to write the
    // label rather than to drop it on a guess.
    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert_eq!(root.field("MaxCharges"), Some(&GffValue::UInt8(0)));
}

/// A field the model says was not there gets nothing written, which is the
/// half that makes the round trip hold.
#[test]
fn an_optional_field_holds_the_absence_rather_than_standing_in_for_it() {
    assert_eq!(
        entry("Useable").absent,
        Absent::Silent(Silence::NotAConstant, Substitute::NoValue)
    );
    assert_eq!(entry("Useable").shape, Shape::Scalar(GffType::UInt8));
    assert_eq!(Probe::default().useable, None);

    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert!(root.field("Useable").is_none(), "absent stays absent");

    let mut root = GffStruct::new(-1);
    Probe {
        useable: Some(true),
        ..Probe::default()
    }
    .write_declared(&mut root);
    assert_eq!(root.field("Useable"), Some(&GffValue::UInt8(1)));
    assert_eq!(Probe::read_declared(&root).useable, Some(true));
}

#[test]
fn an_optional_field_keeps_the_engines_own_finding() {
    let Absent::Resolves(Resolution::Stamped, value, taken) = entry("UsesPerDay").absent else {
        panic!("the engine stamps a value whether or not our model holds one");
    };
    assert_eq!(value.get(), GffValue::UInt8(0));
    assert_eq!(
        taken,
        Taken::PresenceKept,
        "our reader keeps the absence rather than taking the engine's value"
    );
    assert_eq!(Probe::default().uses_per_day, None);
}

#[test]
fn a_derived_substitute_says_so_rather_than_naming_a_value() {
    assert_eq!(
        entry("ModelVariation").absent,
        Absent::Silent(Silence::NotAConstant, Substitute::FromSiblings)
    );
}

/// A container the view models nothing behind still has to be recognised, or a
/// correct file reports an unknown label.
#[test]
fn a_container_entry_declares_a_shape_and_no_children() {
    let Shape::Struct { fields } = entry("SWVarTable").shape else {
        panic!("SWVarTable is a struct");
    };
    assert!(fields.is_empty(), "the view models nothing behind it");

    let Shape::List { element, .. } = entry("VarTable").shape else {
        panic!("VarTable is a list");
    };
    assert!(element.is_empty());

    // Neither is written, and neither reads into anything.
    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert!(root.field("SWVarTable").is_none());
    assert!(root.field("VarTable").is_none());
}

/// An id the engine reads as data cannot be a constant or an index, and an
/// absence standing in for it would be the shape `Positional` exists to avoid.
#[test]
fn an_element_id_the_engine_reads_says_so() {
    let Shape::List { element_id, .. } = entry("Equip_ItemList").shape else {
        panic!("Equip_ItemList is a list");
    };
    assert_eq!(element_id, rakata_formats::schema::ElementId::Meaningful);

    // The write is the view's, so the derive emits nothing for it.
    let mut root = GffStruct::new(-1);
    Probe {
        equipment: vec![Entry::default()],
        ..Probe::default()
    }
    .write_declared(&mut root);
    assert!(root.field("Equip_ItemList").is_none());
}

/// Every label a part carries, in the order the parts are listed.
fn part_labels(parts: &[&'static [rakata_formats::schema::Field]]) -> Vec<&'static str> {
    parts
        .iter()
        .flat_map(|part| part.iter())
        .map(|field| field.label.as_str())
        .collect()
}

/// A flattened child's labels sit at its parent's level, so they arrive as a
/// second part rather than as a nested struct.
#[test]
fn a_flattened_child_is_a_part_beside_its_parents_own() {
    assert_eq!(
        FullScripts::SCHEMA.len(),
        1,
        "the flattened member holds no label of its own"
    );
    assert_eq!(FullScripts::PARTS.len(), 2);
    assert_eq!(part_labels(FullScripts::PARTS), ["OnDamage", "OnCreate"]);

    let mut root = GffStruct::new(-1);
    let scripts = FullScripts {
        base: BaseScripts {
            on_create: ResRef::new("k_on_create").expect("a legal resref"),
        },
        on_damage: ResRef::new("k_on_damage").expect("a legal resref"),
    };
    scripts.write_element(&mut root);
    assert_eq!(
        root.field("OnCreate"),
        Some(&GffValue::ResRef(scripts.base.on_create)),
        "the flattened label is written at this level, not under a child struct"
    );
    assert!(root.field("Base").is_none(), "the member names no label");
    assert_eq!(FullScripts::read_element(&root), scripts);
}

/// A container references its child's parts, so a grandchild's flattened
/// fields stay in the walk. Pointing at the child's `SCHEMA` instead drops
/// them with nothing reporting it, which is why this asserts the labels
/// rather than the shape.
#[test]
fn a_nested_struct_carries_its_childs_flattened_fields() {
    let Shape::Struct { fields } = entry("Player").shape else {
        panic!("Player is a nested struct");
    };
    assert_eq!(
        fields.len(),
        2,
        "Vehicle's own fields, then its flattened group"
    );
    let scripts = fields[0]
        .iter()
        .find(|field| field.label.as_str() == "Scripts")
        .expect("Vehicle declares Scripts");
    let Shape::Struct { fields } = scripts.shape else {
        panic!("Scripts is a nested struct");
    };
    assert_eq!(part_labels(fields), ["OnDamage", "OnCreate"]);
}

/// What the reader hands back for an absent nested struct is the child's own
/// `Default`, which is not an empty struct.
#[test]
fn a_nested_structs_substitute_is_what_the_child_defaults_to() {
    let Absent::Silent(Silence::Unexamined, Substitute::TypeDefault(produced)) =
        entry("Player").absent
    else {
        panic!("no engine value is recorded for a container");
    };
    let GffValue::Struct(inner) = produced.get() else {
        panic!("a nested struct produces a struct");
    };
    assert_eq!(
        inner.field("Track"),
        Some(&GffValue::ResRef(ResRef::blank()))
    );
    assert!(inner.field("Scripts").is_some(), "its own child too");
}

#[test]
fn a_nested_struct_round_trips_through_its_own_label() {
    let mut root = GffStruct::new(-1);
    let value = Probe {
        player: Vehicle {
            scripts: FullScripts {
                base: BaseScripts {
                    on_create: ResRef::new("k_spawn").expect("a legal resref"),
                },
                on_damage: ResRef::blank(),
            },
            track: ResRef::new("m01aa_track").expect("a legal resref"),
            targeting: None,
        },
        ..Probe::default()
    };
    value.write_declared(&mut root);

    let Some(GffValue::Struct(player)) = root.field("Player") else {
        panic!("Player is written as a struct");
    };
    let Some(GffValue::Struct(scripts)) = player.field("Scripts") else {
        panic!("Scripts is written as a struct");
    };
    assert_eq!(
        scripts.field("OnCreate"),
        Some(&GffValue::ResRef(value.player.scripts.base.on_create))
    );
    assert_eq!(Probe::read_declared(&root).player, value.player);
}

/// A nested struct the file need not carry keeps the absence, the same half of
/// the round trip an optional scalar keeps.
#[test]
fn an_optional_nested_struct_stays_absent() {
    assert_eq!(
        entry("Mouse").absent,
        Absent::Silent(Silence::NotAConstant, Substitute::NoValue)
    );
    assert_eq!(Probe::default().mouse, None);

    let mut root = GffStruct::new(-1);
    Probe::default().write_declared(&mut root);
    assert!(root.field("Mouse").is_none(), "absent stays absent");

    let mut root = GffStruct::new(-1);
    Probe {
        mouse: Some(Vehicle::default()),
        ..Probe::default()
    }
    .write_declared(&mut root);
    assert!(matches!(root.field("Mouse"), Some(GffValue::Struct(_))));
    assert_eq!(
        Probe::read_declared(&root).mouse,
        Some(Vehicle::default()),
        "a struct holding nothing reads back as the child's own answer"
    );
}

/// Two lists of one element type share the element's declarations rather than
/// copying them, which is the property that keeps a shared field one
/// declaration in the schema.
#[test]
fn an_element_extra_adds_a_part_and_shares_the_rest() {
    let Shape::List { element, .. } = entry("RepliesList").shape else {
        panic!("RepliesList is a list");
    };
    assert_eq!(
        part_labels(element),
        ["ObjectId", "Dropable", "DisplayInactive"]
    );

    let Shape::List { element: plain, .. } = entry("ItemList").shape else {
        panic!("ItemList is a list");
    };
    assert!(
        std::ptr::eq(element[0], plain[0]),
        "the shared part is one array reached twice, not two copies"
    );
}

/// The extra is a schema fact and nothing more: its codec belongs to whichever
/// member the view puts behind it, so the generated element write emits the
/// element type's labels and not the extra's.
#[test]
fn an_element_extra_generates_no_codec() {
    let mut root = GffStruct::new(-1);
    Probe {
        replies: vec![Entry::default()],
        ..Probe::default()
    }
    .write_declared(&mut root);
    let Some(GffValue::List(items)) = root.field("RepliesList") else {
        panic!("RepliesList is written as a list");
    };
    assert!(items[0].field("ObjectId").is_some());
    assert!(items[0].field("DisplayInactive").is_none());
}

/// A flattened group whose presence is a rule no attribute states keeps its
/// declarations in the schema and its codec on the view. Both halves are the
/// view's, so the derive writing either would be writing over the rule.
#[test]
fn a_hatched_flatten_declares_its_labels_and_generates_no_codec() {
    assert_eq!(
        part_labels(Vehicle::PARTS),
        ["Scripts", "Track", "Sensing_Radius", "Inaccuracy"]
    );

    // Absent from `write_declared`, which is the half the derive supplies.
    let mut root = GffStruct::new(-1);
    let carried = Vehicle {
        targeting: Some(Targeting {
            sensing_radius: 30.0,
            inaccuracy: 0.5,
        }),
        ..Vehicle::default()
    };
    carried.write_declared(&mut root);
    assert!(root.field("Sensing_Radius").is_none());
    assert_eq!(Vehicle::read_declared(&root).targeting, None);

    // Present through the view's own pair.
    let mut root = GffStruct::new(-1);
    carried.write_element(&mut root);
    assert_eq!(root.field("Sensing_Radius"), Some(&GffValue::Single(30.0)));
    assert_eq!(Vehicle::read_element(&root).targeting, carried.targeting);

    // A partial group is one the rule rejects, and the rule is the view's.
    let mut partial = GffStruct::new(-1);
    rakata_formats::gff::upsert_field(
        &mut partial,
        gff_label!("Sensing_Radius"),
        GffValue::Single(30.0),
    );
    assert_eq!(Vehicle::read_element(&partial).targeting, None);
}

/// A split is an addition to a list, not a kind of list: the common fields are
/// the element, declared once, and the arms say what fills in the rest.
#[test]
fn a_split_leaves_the_common_fields_in_the_element() {
    let Shape::List {
        element,
        element_id,
        split,
    } = entry("Creature List").shape
    else {
        panic!("Creature List is a list");
    };
    assert_eq!(part_labels(element), ["XPosition", "YPosition"]);
    assert_eq!(element_id, rakata_formats::schema::ElementId::Fixed(4));

    let split = split.expect("the list declares a split");
    assert_eq!(split.selector.as_str(), "UseTemplates");

    // Neither arm repeats the common block. The element is that block, and
    // an arm holds it as a plain member its own codec writes, so it is one
    // declaration reached from the element rather than three.
    assert_eq!(part_labels(split.when_set), ["TemplateResRef"]);
    assert_eq!(part_labels(split.when_clear), ["Tag", "ObjectId"]);
}

/// The templated arm is one label, which is the property that makes the common
/// block carry almost everything and the saved arm carry the object.
#[test]
fn the_templated_arm_is_a_single_label() {
    let Shape::List { split, .. } = entry("Creature List").shape else {
        panic!("Creature List is a list");
    };
    let split = split.expect("the list declares a split");
    assert_eq!(
        part_labels(split.when_set).len(),
        1,
        "every measured GIT list's templated arm is one label"
    );
    assert!(part_labels(split.when_clear).len() > part_labels(split.when_set).len());
}

/// `modelled` separates a declared label from one the view holds a member for.
///
/// Both directions, because the fact is a boolean and a test naming only one
/// side passes just as well if the flag is inverted. The four `gff_entry`
/// declarations on `Probe` are exactly its unmodelled set, and every other
/// entry in its schema is a member.
#[test]
fn only_the_declared_only_labels_report_as_unmodelled() {
    const DECLARED_ONLY: &[&str] = &["Repos_PosY", "SWVarTable", "VarTable", "ObjectId"];

    let mut seen = 0;
    for field in &Probe::SCHEMA {
        seen += 1;
        let declared_only = DECLARED_ONLY.contains(&field.label.as_str());
        assert_eq!(
            field.modelled,
            !declared_only,
            "{} is {}modelled and reports the opposite",
            field.label,
            if declared_only { "un" } else { "" }
        );
    }
    assert_eq!(
        seen,
        Probe::SCHEMA.len(),
        "the walk skipped part of the schema"
    );
    assert!(
        DECLARED_ONLY
            .iter()
            .all(|label| Probe::SCHEMA.iter().any(|f| f.label == *label)),
        "every name in the list has to reach an entry, or the list has rotted"
    );
}

// =========================================================================
// The type-by-kind matrix
// =========================================================================
//
// Every GFF type a scalar can be, declared at every absent-kind. Ported from
// the old derive's probe, which could not outlive the derive it tested, so
// there was no after in which to port it.
//
// The coverage test elsewhere in this file walks a fixed label list on one
// struct, which answers a narrower question: that the labels it names are
// declared. This answers whether the derive can express every type at every
// kind at all, which is the question a new kind or a new type would break.

/// Every type at `stamped`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct ProbeStamped {
    /// `at_text` at `stamped`.
    #[gff(at_text, unexamined, stamped = "d".to_owned())]
    pub at_text: String,
    /// `at_resref` at `stamped`.
    #[gff(at_resref, unexamined, stamped = ResRef::new("d").expect("valid"))]
    pub at_resref: ResRef,
    /// `at_u8` at `stamped`.
    #[gff(at_u8, unexamined, stamped = 7)]
    pub at_u8: u8,
    /// `at_u16` at `stamped`.
    #[gff(at_u16, unexamined, stamped = 7)]
    pub at_u16: u16,
    /// `at_u32` at `stamped`.
    #[gff(at_u32, unexamined, stamped = 7)]
    pub at_u32: u32,
    /// `at_u64` at `stamped`.
    #[gff(at_u64, unexamined, stamped = 7)]
    pub at_u64: u64,
    /// `at_i8` at `stamped`.
    #[gff(at_i8, unexamined, stamped = -7)]
    pub at_i8: i8,
    /// `at_i16` at `stamped`.
    #[gff(at_i16, unexamined, stamped = -7)]
    pub at_i16: i16,
    /// `at_i32` at `stamped`.
    #[gff(at_i32, unexamined, stamped = -7)]
    pub at_i32: i32,
    /// `at_f32` at `stamped`.
    #[gff(at_f32, unexamined, stamped = 0.5)]
    pub at_f32: f32,
    /// `at_bool` at `stamped`.
    #[gff(at_bool, unexamined, stamped = true)]
    pub at_bool: bool,
    /// `at_locstring` at `stamped`.
    #[gff(at_locstring, unexamined, stamped)]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `stamped`.
    #[gff(at_binary, unexamined, stamped = vec![1u8, 2])]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `stamped`.
    #[gff(at_vector3, unexamined, stamped = [1.0, 2.0, 3.0])]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `stamped`.
    #[gff(at_vector4, unexamined, stamped = [1.0, 2.0, 3.0, 4.0])]
    pub at_vector4: [f32; 4],
}

/// Every type at `constructed`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct ProbeConstructed {
    /// `at_text` at `constructed`.
    #[gff(at_text, unexamined, constructed = "d".to_owned())]
    pub at_text: String,
    /// `at_resref` at `constructed`.
    #[gff(at_resref, unexamined, constructed = ResRef::new("d").expect("valid"))]
    pub at_resref: ResRef,
    /// `at_u8` at `constructed`.
    #[gff(at_u8, unexamined, constructed = 7)]
    pub at_u8: u8,
    /// `at_u16` at `constructed`.
    #[gff(at_u16, unexamined, constructed = 7)]
    pub at_u16: u16,
    /// `at_u32` at `constructed`.
    #[gff(at_u32, unexamined, constructed = 7)]
    pub at_u32: u32,
    /// `at_u64` at `constructed`.
    #[gff(at_u64, unexamined, constructed = 7)]
    pub at_u64: u64,
    /// `at_i8` at `constructed`.
    #[gff(at_i8, unexamined, constructed = -7)]
    pub at_i8: i8,
    /// `at_i16` at `constructed`.
    #[gff(at_i16, unexamined, constructed = -7)]
    pub at_i16: i16,
    /// `at_i32` at `constructed`.
    #[gff(at_i32, unexamined, constructed = -7)]
    pub at_i32: i32,
    /// `at_f32` at `constructed`.
    #[gff(at_f32, unexamined, constructed = 0.5)]
    pub at_f32: f32,
    /// `at_bool` at `constructed`.
    #[gff(at_bool, unexamined, constructed = true)]
    pub at_bool: bool,
    /// `at_locstring` at `constructed`.
    #[gff(at_locstring, unexamined, constructed)]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `constructed`.
    #[gff(at_binary, unexamined, constructed = vec![1u8, 2])]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `constructed`.
    #[gff(at_vector3, unexamined, constructed = [1.0, 2.0, 3.0])]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `constructed`.
    #[gff(at_vector4, unexamined, constructed = [1.0, 2.0, 3.0, 4.0])]
    pub at_vector4: [f32; 4],
}

/// Every type at `not_a_constant`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct ProbeNotAConstant {
    /// `at_text` at `not_a_constant`.
    #[gff(at_text, unexamined, not_a_constant = "d".to_owned())]
    pub at_text: String,
    /// `at_resref` at `not_a_constant`.
    #[gff(at_resref, unexamined, not_a_constant = ResRef::new("d").expect("valid"))]
    pub at_resref: ResRef,
    /// `at_u8` at `not_a_constant`.
    #[gff(at_u8, unexamined, not_a_constant = 7)]
    pub at_u8: u8,
    /// `at_u16` at `not_a_constant`.
    #[gff(at_u16, unexamined, not_a_constant = 7)]
    pub at_u16: u16,
    /// `at_u32` at `not_a_constant`.
    #[gff(at_u32, unexamined, not_a_constant = 7)]
    pub at_u32: u32,
    /// `at_u64` at `not_a_constant`.
    #[gff(at_u64, unexamined, not_a_constant = 7)]
    pub at_u64: u64,
    /// `at_i8` at `not_a_constant`.
    #[gff(at_i8, unexamined, not_a_constant = -7)]
    pub at_i8: i8,
    /// `at_i16` at `not_a_constant`.
    #[gff(at_i16, unexamined, not_a_constant = -7)]
    pub at_i16: i16,
    /// `at_i32` at `not_a_constant`.
    #[gff(at_i32, unexamined, not_a_constant = -7)]
    pub at_i32: i32,
    /// `at_f32` at `not_a_constant`.
    #[gff(at_f32, unexamined, not_a_constant = 0.5)]
    pub at_f32: f32,
    /// `at_bool` at `not_a_constant`.
    #[gff(at_bool, unexamined, not_a_constant = true)]
    pub at_bool: bool,
    /// `at_locstring` at `not_a_constant`.
    #[gff(at_locstring, unexamined, not_a_constant)]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `not_a_constant`.
    #[gff(at_binary, unexamined, not_a_constant = vec![1u8, 2])]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `not_a_constant`.
    #[gff(at_vector3, unexamined, not_a_constant = [1.0, 2.0, 3.0])]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `not_a_constant`.
    #[gff(at_vector4, unexamined, not_a_constant = [1.0, 2.0, 3.0, 4.0])]
    pub at_vector4: [f32; 4],
}

/// Every type at `undefined`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct ProbeUndefined {
    /// `at_text` at `undefined`.
    #[gff(at_text, unexamined, undefined = "d".to_owned())]
    pub at_text: String,
    /// `at_resref` at `undefined`.
    #[gff(at_resref, unexamined, undefined = ResRef::new("d").expect("valid"))]
    pub at_resref: ResRef,
    /// `at_u8` at `undefined`.
    #[gff(at_u8, unexamined, undefined = 7)]
    pub at_u8: u8,
    /// `at_u16` at `undefined`.
    #[gff(at_u16, unexamined, undefined = 7)]
    pub at_u16: u16,
    /// `at_u32` at `undefined`.
    #[gff(at_u32, unexamined, undefined = 7)]
    pub at_u32: u32,
    /// `at_u64` at `undefined`.
    #[gff(at_u64, unexamined, undefined = 7)]
    pub at_u64: u64,
    /// `at_i8` at `undefined`.
    #[gff(at_i8, unexamined, undefined = -7)]
    pub at_i8: i8,
    /// `at_i16` at `undefined`.
    #[gff(at_i16, unexamined, undefined = -7)]
    pub at_i16: i16,
    /// `at_i32` at `undefined`.
    #[gff(at_i32, unexamined, undefined = -7)]
    pub at_i32: i32,
    /// `at_f32` at `undefined`.
    #[gff(at_f32, unexamined, undefined = 0.5)]
    pub at_f32: f32,
    /// `at_bool` at `undefined`.
    #[gff(at_bool, unexamined, undefined = true)]
    pub at_bool: bool,
    /// `at_locstring` at `undefined`.
    #[gff(at_locstring, unexamined, undefined)]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `undefined`.
    #[gff(at_binary, unexamined, undefined = vec![1u8, 2])]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `undefined`.
    #[gff(at_vector3, unexamined, undefined = [1.0, 2.0, 3.0])]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `undefined`.
    #[gff(at_vector4, unexamined, undefined = [1.0, 2.0, 3.0, 4.0])]
    pub at_vector4: [f32; 4],
}

/// Every type at `unanswered`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct ProbeUnanswered {
    /// `at_text` at `unanswered`.
    #[gff(at_text, unexamined, unanswered = "d".to_owned())]
    pub at_text: String,
    /// `at_resref` at `unanswered`.
    #[gff(at_resref, unexamined, unanswered = ResRef::new("d").expect("valid"))]
    pub at_resref: ResRef,
    /// `at_u8` at `unanswered`.
    #[gff(at_u8, unexamined, unanswered = 7)]
    pub at_u8: u8,
    /// `at_u16` at `unanswered`.
    #[gff(at_u16, unexamined, unanswered = 7)]
    pub at_u16: u16,
    /// `at_u32` at `unanswered`.
    #[gff(at_u32, unexamined, unanswered = 7)]
    pub at_u32: u32,
    /// `at_u64` at `unanswered`.
    #[gff(at_u64, unexamined, unanswered = 7)]
    pub at_u64: u64,
    /// `at_i8` at `unanswered`.
    #[gff(at_i8, unexamined, unanswered = -7)]
    pub at_i8: i8,
    /// `at_i16` at `unanswered`.
    #[gff(at_i16, unexamined, unanswered = -7)]
    pub at_i16: i16,
    /// `at_i32` at `unanswered`.
    #[gff(at_i32, unexamined, unanswered = -7)]
    pub at_i32: i32,
    /// `at_f32` at `unanswered`.
    #[gff(at_f32, unexamined, unanswered = 0.5)]
    pub at_f32: f32,
    /// `at_bool` at `unanswered`.
    #[gff(at_bool, unexamined, unanswered = true)]
    pub at_bool: bool,
    /// `at_locstring` at `unanswered`.
    #[gff(at_locstring, unexamined, unanswered)]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `unanswered`.
    #[gff(at_binary, unexamined, unanswered = vec![1u8, 2])]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `unanswered`.
    #[gff(at_vector3, unexamined, unanswered = [1.0, 2.0, 3.0])]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `unanswered`.
    #[gff(at_vector4, unexamined, unanswered = [1.0, 2.0, 3.0, 4.0])]
    pub at_vector4: [f32; 4],
}

/// Every type at `unexamined`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct ProbeUnexamined {
    /// `at_text` at `unexamined`.
    #[gff(at_text, unexamined, unexamined = "d".to_owned())]
    pub at_text: String,
    /// `at_resref` at `unexamined`.
    #[gff(at_resref, unexamined, unexamined = ResRef::new("d").expect("valid"))]
    pub at_resref: ResRef,
    /// `at_u8` at `unexamined`.
    #[gff(at_u8, unexamined, unexamined = 7)]
    pub at_u8: u8,
    /// `at_u16` at `unexamined`.
    #[gff(at_u16, unexamined, unexamined = 7)]
    pub at_u16: u16,
    /// `at_u32` at `unexamined`.
    #[gff(at_u32, unexamined, unexamined = 7)]
    pub at_u32: u32,
    /// `at_u64` at `unexamined`.
    #[gff(at_u64, unexamined, unexamined = 7)]
    pub at_u64: u64,
    /// `at_i8` at `unexamined`.
    #[gff(at_i8, unexamined, unexamined = -7)]
    pub at_i8: i8,
    /// `at_i16` at `unexamined`.
    #[gff(at_i16, unexamined, unexamined = -7)]
    pub at_i16: i16,
    /// `at_i32` at `unexamined`.
    #[gff(at_i32, unexamined, unexamined = -7)]
    pub at_i32: i32,
    /// `at_f32` at `unexamined`.
    #[gff(at_f32, unexamined, unexamined = 0.5)]
    pub at_f32: f32,
    /// `at_bool` at `unexamined`.
    #[gff(at_bool, unexamined, unexamined = true)]
    pub at_bool: bool,
    /// `at_locstring` at `unexamined`.
    #[gff(at_locstring, unexamined, unexamined)]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `unexamined`.
    #[gff(at_binary, unexamined, unexamined = vec![1u8, 2])]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `unexamined`.
    #[gff(at_vector3, unexamined, unexamined = [1.0, 2.0, 3.0])]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `unexamined`.
    #[gff(at_vector4, unexamined, unexamined = [1.0, 2.0, 3.0, 4.0])]
    pub at_vector4: [f32; 4],
}

/// Every type the matrix declares, with the wire type it must record.
const TYPES: &[(&str, GffType)] = &[
    ("at_text", GffType::String),
    ("at_resref", GffType::ResRef),
    ("at_u8", GffType::UInt8),
    ("at_u16", GffType::UInt16),
    ("at_u32", GffType::UInt32),
    ("at_u64", GffType::UInt64),
    ("at_i8", GffType::Int8),
    ("at_i16", GffType::Int16),
    ("at_i32", GffType::Int32),
    ("at_f32", GffType::Single),
    ("at_bool", GffType::UInt8),
    ("at_locstring", GffType::LocalizedString),
    ("at_binary", GffType::Binary),
    ("at_vector3", GffType::Vector3),
    ("at_vector4", GffType::Vector4),
];

/// Every struct the matrix declares, by the kind it carries.
const KIND_SCHEMAS: &[(&str, &[Field])] = &[
    ("stamped", &ProbeStamped::SCHEMA),
    ("constructed", &ProbeConstructed::SCHEMA),
    ("not_a_constant", &ProbeNotAConstant::SCHEMA),
    ("undefined", &ProbeUndefined::SCHEMA),
    ("unanswered", &ProbeUnanswered::SCHEMA),
    ("unexamined", &ProbeUnexamined::SCHEMA),
];

/// One populated value per type, for the round trip.
fn populated_stamped() -> ProbeStamped {
    ProbeStamped {
        at_text: "live".to_owned(),
        at_resref: ResRef::new("live").expect("valid"),
        at_u8: 11,
        at_u16: 11,
        at_u32: 11,
        at_u64: 11,
        at_i8: -11,
        at_i16: -11,
        at_i32: -11,
        at_f32: 1.5,
        at_bool: false,
        at_locstring: GffLocalizedString::new(StrRef::from_raw(9)),
        at_binary: vec![9, 9],
        at_vector3: [4.0, 5.0, 6.0],
        at_vector4: [4.0, 5.0, 6.0, 7.0],
    }
}

#[test]
fn the_matrix_reaches_every_type_at_every_kind() {
    // Arrival first. Every assertion below is over this set, and a green
    // result over an empty one is the failure this catches.
    let mut reached = 0;
    for (kind, schema) in KIND_SCHEMAS {
        let labels: Vec<&str> = schema.iter().map(|entry| entry.label.as_str()).collect();
        reached += labels.len();
        assert_eq!(
            labels.len(),
            TYPES.len(),
            "{kind} declares {} entries for {} types",
            labels.len(),
            TYPES.len()
        );
        for (label, _) in TYPES {
            assert!(labels.contains(label), "{kind} never carries {label}");
        }
    }
    assert_eq!(
        reached, KINDS_TIMES_TYPES,
        "the walk did not reach the whole matrix"
    );
}

/// Every kind crossed with every type, which is what the matrix is.
const KINDS_TIMES_TYPES: usize = KIND_SCHEMAS.len() * TYPES.len();

#[test]
fn every_entry_records_the_type_the_writer_emits() {
    // The check the round trip cannot make. `get_i16` accepts an `Int32`, so
    // a writer emitting the wrong encoding round-trips green; only the
    // declared type catches it.
    let mut written = GffStruct::new(-1);
    populated_stamped().write_declared(&mut written);
    for entry in &ProbeStamped::SCHEMA {
        let field = written
            .field(entry.label.as_str())
            .unwrap_or_else(|| panic!("{} was not written at all", entry.label));
        let Shape::Scalar(declared) = entry.shape else {
            panic!("{} is a scalar in the matrix", entry.label);
        };
        assert_eq!(
            gff_value_type(field),
            declared,
            "{} is written as {:?} but its entry declares {declared:?}",
            entry.label,
            gff_value_type(field),
        );
    }
    for (label, expected) in TYPES {
        let entry = ProbeStamped::SCHEMA
            .iter()
            .find(|e| e.label == *label)
            .expect("the matrix declares it");
        assert_eq!(entry.shape, Shape::Scalar(*expected), "{label}");
    }
}

#[test]
fn every_type_survives_a_round_trip() {
    let original = populated_stamped();
    let mut written = GffStruct::new(-1);
    original.write_declared(&mut written);
    assert_eq!(ProbeStamped::read_declared(&written), original);
}
