//! What the schema says about a node the user is standing on.
//!
//! The tree edits whatever file it was pointed at, so it holds a `GffDocument`
//! and no view type. Every schema entry point wants one, and the two crates
//! that own views each answer for their own from a container's magic. This asks
//! both and turns the answer into the two questions the tree actually has: what
//! id does a new element of this list carry, and what type does this label hold.
//!
//! # Best effort by design
//!
//! Every function here answers "nothing is modelled there" rather than failing.
//! A save carries files no view covers, a mod carries labels no view declares,
//! and both are ordinary rather than wrong. The tree's job is to let a user edit
//! what the file holds; the schema is decoration over that, and its absence
//! costs a pre-filled default rather than the edit.

use rakata_core::ResRef;
use rakata_formats::gff::GffLabel;
use rakata_formats::schema::{
    gff_value_type, Absent, ElementId, Field, FieldRoute, GffType, Shape, Substitute,
};
use rakata_formats::{
    GffDocument, GffLocalizedString, GffPath, GffPathSegment, GffStruct, GffValue,
};

/// The schema parts for a document's container, from whichever crate owns it.
///
/// Asked of both because the ownership is split: `rakata-generics` holds the
/// blueprint and area views, `rakata-save` the four sidecars. Neither knows the
/// other's magics, so a caller wanting the whole answer asks both, and at most
/// one can hit.
fn parts_of(document: &GffDocument) -> Option<&'static [&'static [Field]]> {
    let magic = document.gff().file_type;
    rakata_generics::schema_for(magic).or_else(|| rakata_save::schema_for(magic))
}

/// The schema entry for the node `at` names, if a view declares one.
///
/// `None` covers every ordinary way this comes up short: a container no view
/// models, a label a mod added, a path through a list arm that does not declare
/// it, and a label declared twice by two arms of a split, which resolves to a
/// location without resolving to one entry.
pub(super) fn field_at(document: &GffDocument, at: &GffPath) -> Option<&'static Field> {
    let parts = parts_of(document)?;
    match FieldRoute::from(at).field_under(parts).ok()?.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

/// The type the schema declares for `label` directly inside `parent`.
///
/// What lets the add-field dialog stop asking a question the format has already
/// answered. A label a view declares can only hold the type it declares, so
/// offering the user sixteen of them would be offering fifteen wrong ones.
///
/// `None` where nothing is declared there, which leaves the choice open.
pub(super) fn declared_type(
    document: &GffDocument,
    parent: &GffPath,
    label: GffLabel,
) -> Option<GffType> {
    let mut segments = parent.segments().to_vec();
    segments.push(GffPathSegment::Field(label));
    let field = field_at(document, &GffPath::new(segments))?;
    Some(match field.shape {
        Shape::Scalar(kind) => kind,
        Shape::Struct { .. } => GffType::Struct,
        Shape::List { .. } => GffType::List,
    })
}

/// Where a newly added field's starting value came from.
///
/// Three states rather than a value, because they are not equally trustworthy
/// and the dialog has to say which one it is showing. A zero presented as an
/// answer is the thing this distinction exists to stop.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum StartingValue {
    /// What the engine resolves the label to when it is missing.
    ///
    /// The only genuinely safe start. The field was absent a moment ago, so
    /// writing this value explicitly leaves engine behaviour exactly where it
    /// was and the user changes it from there.
    Engine(GffValue),
    /// This layer's own recorded substitute for the missing label.
    ///
    /// The schema says the engine names no value here and records what our
    /// reader hands back instead. A decision somebody wrote down, but ours
    /// rather than the engine's, so it is not the same claim as `Engine`.
    Ours(GffValue),
    /// Nothing is on record, so the field's type decided.
    ///
    /// Named rather than folded in with the others. A plain zero is what gets
    /// written when nobody asked the question, and for a field naming a thing
    /// rather than counting one it is not neutral: object ids start at zero, so
    /// a zero written here points at whichever object the engine numbered
    /// first rather than at nothing.
    Unmodelled(GffValue),
}

impl StartingValue {
    /// The value itself.
    pub(super) fn value(&self) -> &GffValue {
        match self {
            Self::Engine(value) | Self::Ours(value) | Self::Unmodelled(value) => value,
        }
    }

    /// What to tell the user about how much this value can be trusted.
    pub(super) fn explain(&self) -> &'static str {
        match self {
            Self::Engine(_) => {
                "what the engine reads when this label is missing, so adding it \
                                with this value changes nothing on its own"
            }
            Self::Ours(_) => {
                "this tool's recorded stand-in. The engine names no value for a \
                              missing label here"
            }
            Self::Unmodelled(_) => {
                "nothing is on record for this label, so this is its type's \
                                    zero rather than an answer. Check it before saving"
            }
        }
    }
}

/// What a newly added field should start at, and how well founded that is.
///
/// Asks the schema before the type. A field the engine resolves to a value when
/// absent has exactly one safe starting point, and it is that value: the field
/// was missing a moment ago, so writing it explicitly is a no-op the user can
/// then edit from. Reaching for the type's zero instead is how a hand-added
/// `ObjectId` would come out pointing at a real object rather than at
/// `OBJECT_INVALID`.
///
/// A `label` of `None` is a box the user has not filled in yet, which the
/// schema cannot answer for either.
pub(super) fn starting_value(
    document: &GffDocument,
    parent: &GffPath,
    label: Option<GffLabel>,
    kind: GffType,
) -> StartingValue {
    let recorded = label.and_then(|label| {
        let mut segments = parent.segments().to_vec();
        segments.push(GffPathSegment::Field(label));
        field_at(document, &GffPath::new(segments))
    });
    let recorded = recorded.and_then(|field| {
        match field.absent {
            // The engine's own answer, whether or not our reader takes it: the
            // question here is what the engine does, and `Taken` is about what
            // we hand a caller.
            Absent::Resolves(_, produced, _) => Some(StartingValue::Engine(produced.get())),
            Absent::Silent(_, Substitute::Ours(produced)) => {
                Some(StartingValue::Ours(produced.get()))
            }
            // `TypeDefault` is the type deciding, which is what the fallback
            // below does anyway and wants saying so rather than dressing up.
            // The rest name no value at all.
            Absent::Silent(_, Substitute::TypeDefault(_))
            | Absent::Silent(_, Substitute::NoValue)
            | Absent::Silent(_, Substitute::FromSiblings) => None,
        }
    });

    match recorded {
        // A schema whose recorded value disagrees with its own declared shape
        // would insert a field of the wrong type, which `insert_at` cannot
        // catch because nothing below this layer consults a schema.
        Some(found) if gff_value_type(found.value()) == kind => found,
        _ => StartingValue::Unmodelled(seed(kind)),
    }
}

/// The value a field of `kind` starts at when nothing is modelled for it.
///
/// The tool's choice rather than anything the format says, which is only an
/// honest position where the schema has nothing. Callers reach this through
/// [`starting_value`], which asks the schema first.
fn seed(kind: GffType) -> GffValue {
    match kind {
        GffType::UInt8 => GffValue::UInt8(0),
        GffType::Int8 => GffValue::Int8(0),
        GffType::UInt16 => GffValue::UInt16(0),
        GffType::Int16 => GffValue::Int16(0),
        GffType::UInt32 => GffValue::UInt32(0),
        GffType::Int32 => GffValue::Int32(0),
        GffType::UInt64 => GffValue::UInt64(0),
        GffType::Int64 => GffValue::Int64(0),
        GffType::Single => GffValue::Single(0.0),
        GffType::Double => GffValue::Double(0.0),
        GffType::String => GffValue::String(String::new()),
        GffType::ResRef => GffValue::ResRef(ResRef::default()),
        GffType::LocalizedString => GffValue::LocalizedString(GffLocalizedString::default()),
        GffType::Binary => GffValue::Binary(Vec::new()),
        GffType::Vector3 => GffValue::Vector3([0.0; 3]),
        GffType::Vector4 => GffValue::Vector4([0.0; 4]),
        GffType::Struct => GffValue::Struct(Box::new(GffStruct::new(0))),
        GffType::List => GffValue::List(Vec::new()),
    }
}

/// What id a new element of the list `at` names should carry.
///
/// The whole point of reaching the schema from the tree. Several lists have the
/// engine test an element's struct id and silently skip one that does not match,
/// so a value invented here is not a cosmetic default: it decides whether the
/// element the user just added exists as far as the game is concerned.
pub(super) fn new_element_id(document: &GffDocument, at: &GffPath) -> ElementIdChoice {
    let declared = field_at(document, at).and_then(|field| match field.shape {
        Shape::List { element_id, .. } => Some(element_id),
        Shape::Scalar(_) | Shape::Struct { .. } => None,
    });

    // A list nothing declares is the same position as one declared
    // `Unexamined`: no rule is on record either way.
    match declared.unwrap_or(ElementId::Unexamined) {
        // A loader demands these, so they are not the user's to choose. Getting
        // one wrong costs the element rather than misplacing it.
        ElementId::Fixed(id) => ElementIdChoice::Settled(id),
        ElementId::Positional => ElementIdChoice::Settled(next_index(document, at)),
        // Every writer puts this there and no loader tests it, so it is a
        // starting value rather than a requirement.
        ElementId::Unenforced { writes, .. } => ElementIdChoice::Suggested(writes),
        // The id is data. `Equip_ItemList`'s is the equipment slot, so copying
        // the element above would equip into whichever slot that one occupies,
        // with nothing in the file to say the wrong thing happened.
        ElementId::Meaningful => ElementIdChoice::Ask,
        // Nobody has established a rule, so the file's own habit is the best
        // evidence available and an empty list leaves none.
        ElementId::Unexamined => match last_element_id(document, at) {
            Some(id) => ElementIdChoice::Suggested(id),
            None => ElementIdChoice::Ask,
        },
    }
}

/// What a new element's index would be, which is what `Positional` means.
///
/// A path naming no list answers zero, matching the list the append would
/// refuse anyway. Nothing is written on the strength of this alone.
fn next_index(document: &GffDocument, at: &GffPath) -> i32 {
    let length = match document.gff().root.get(at) {
        Ok(GffValue::List(elements)) => elements.len(),
        _ => 0,
    };
    // Through a narrow conversion rather than a cast. A list long enough to
    // overflow would not fit a GFF's own 32-bit count either.
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// The id the last element of the list carries, if it has one.
fn last_element_id(document: &GffDocument, at: &GffPath) -> Option<i32> {
    match document.gff().root.get(at) {
        Ok(GffValue::List(elements)) => elements.last().map(|element| element.struct_id),
        _ => None,
    }
}

/// How much say the user has over a new element's struct id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ElementIdChoice {
    /// The schema fixes it. Shown, not offered.
    Settled(i32),
    /// A value to start from, which the user may change.
    Suggested(i32),
    /// Nothing can be suggested and the user has to say.
    ///
    /// Distinct from `Suggested(0)`. A zero offered as a default reads as an
    /// answer, and for a `Meaningful` id it would be one: the wrong slot.
    Ask,
}

impl ElementIdChoice {
    /// The value to show, which is nothing at all where there is no suggestion.
    pub(super) fn shown(self) -> Option<i32> {
        match self {
            Self::Settled(id) | Self::Suggested(id) => Some(id),
            Self::Ask => None,
        }
    }

    /// Whether the user may type over it.
    pub(super) fn editable(self) -> bool {
        matches!(self, Self::Suggested(_) | Self::Ask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::str::FromStr as _;

    use rakata_extract::GameVfs;

    use crate::session::{DocumentId, SaveSession};

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// A creature blueprint, which is where three of the five id rules are
    /// declared on real lists rather than made up for a test.
    const UTC: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utc"
    ));

    /// An area layout, which is where the fifth id rule is declared.
    const GIT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.git"
    ));

    fn creature() -> GffDocument {
        GffDocument::open(UTC).expect("the fixture is a UTC")
    }

    fn area_layout() -> GffDocument {
        GffDocument::open(GIT).expect("the fixture is a GIT")
    }

    fn sidecar(name: &str) -> GffDocument {
        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");
        session
            .document(&DocumentId::Sidecar(name.to_owned()))
            .expect("the sidecar opens")
            .clone()
    }

    fn path(text: &str) -> GffPath {
        GffPath::from_str(text).expect("the test's own address")
    }

    /// A save sidecar reaches its own crate's schema, which is the half a
    /// generics-only lookup would have missed.
    #[test]
    fn a_sidecar_resolves_against_the_save_crate() {
        let document = sidecar("PARTYTABLE.res");
        assert!(
            parts_of(&document).is_some(),
            "`PT  ` reached neither crate"
        );
        assert!(
            field_at(&document, &path("JNL_Entries")).is_some(),
            "a label the party table declares resolved to nothing"
        );
    }

    /// Every seed carries the type it was asked for.
    ///
    /// Driven off `GffType::ALL` rather than a list written here, so a wire
    /// type added to the format arrives in this test on its own. What it
    /// catches is the copy-paste an eighteen-arm match invites: an arm handing
    /// back the neighbouring variant still compiles, still produces a value,
    /// and would have the dialog offer one type and insert another.
    #[test]
    fn every_seed_is_the_type_it_was_asked_for() {
        for wanted in GffType::ALL {
            assert_eq!(
                rakata_formats::schema::gff_value_type(&seed(*wanted)),
                *wanted,
                "the seed for `{}` came back as something else",
                wanted.name()
            );
        }
    }

    /// A field the engine resolves when absent starts at that value, not zero.
    ///
    /// The case this whole distinction exists for. A GIT object's `ObjectId` is
    /// stamped `OBJECT_INVALID`, which is `0x7F000000` and not `0`. Zero is a
    /// real object id, so a field added by hand holding zero would not read as
    /// "no object": it would point at whichever object the engine numbered
    /// first, and nothing in the file would say so.
    #[test]
    fn an_object_reference_starts_at_the_sentinel_rather_than_at_zero() {
        let document = area_layout();
        let inside = GffPath::from_str("Creature List[0]").expect("the test's own address");
        let label = GffLabel::new("ObjectId").expect("the test's own label fits");

        let kind = declared_type(&document, &inside, label)
            .expect("a saved GIT object declares its own id");
        let start = starting_value(&document, &inside, Some(label), kind);

        assert!(
            matches!(start, StartingValue::Engine(_)),
            "an object reference was not recognised as one the engine resolves"
        );
        assert_eq!(
            start.value(),
            &GffValue::UInt32(0x7F00_0000),
            "an object reference did not start at OBJECT_INVALID"
        );
        assert_ne!(
            start.value(),
            &seed(kind),
            "the schema's answer and the type's zero came out the same, so this \
             fixture cannot tell the two apart"
        );
    }

    /// A label the schema declares fixes the type, so the dialog stops asking.
    #[test]
    fn a_declared_label_answers_its_own_type() {
        let document = creature();
        let root = GffPath::default();
        let label = |text: &str| GffLabel::new(text).expect("the test's own label fits");

        assert_eq!(
            declared_type(&document, &root, label("ItemList")),
            Some(GffType::List),
            "a declared list did not answer as a list"
        );
        assert_eq!(
            declared_type(&document, &root, label("TemplateResRef")),
            Some(GffType::ResRef)
        );
    }

    /// A label nothing declares leaves the type open rather than picking one.
    #[test]
    fn an_undeclared_label_leaves_the_type_to_the_user() {
        let document = creature();
        let label = GffLabel::new("RakataOwnField").expect("the test's own label fits");
        assert_eq!(
            declared_type(&document, &GffPath::default(), label),
            None,
            "a label no view declares was given a type anyway"
        );
    }

    /// A label no view declares is answered rather than failed.
    ///
    /// The case a mod produces, and the tree has to keep working over it.
    #[test]
    fn a_label_nothing_models_answers_nothing() {
        let document = sidecar("PARTYTABLE.res");
        assert_eq!(field_at(&document, &path("RakataNotAField")), None);
    }

    /// An equipment slot is asked for and never guessed.
    ///
    /// The case the whole policy exists for. `Equip_ItemList`'s struct id **is**
    /// the slot the item occupies, and no field repeats it, so an element
    /// written with the id of the one above it equips into that element's slot
    /// with nothing in the file to say the wrong thing happened. Suggesting
    /// anything here is suggesting a wrong answer that looks like a right one.
    #[test]
    fn an_equipment_slot_is_asked_for_and_never_guessed() {
        let document = creature();
        let at = path("Equip_ItemList");
        let GffValue::List(elements) = document.gff().root.get(&at).expect("the list is there")
        else {
            unreachable!("Equip_ItemList is a list")
        };
        assert!(
            !elements.is_empty(),
            "the fixture equips nothing, so this asserts nothing"
        );

        let choice = new_element_id(&document, &at);
        assert_eq!(choice, ElementIdChoice::Ask);
        assert_eq!(
            choice.shown(),
            None,
            "an equipment slot was offered a default"
        );
    }

    /// A list whose loader demands one id gets it, and does not offer it.
    ///
    /// `SkillList` is declared `Fixed(0)`. An element carrying anything else is
    /// skipped, so this is not the user's to pick.
    #[test]
    fn a_list_whose_loader_demands_an_id_settles_on_it() {
        let document = creature();
        let choice = new_element_id(&document, &path("SkillList"));
        assert_eq!(choice, ElementIdChoice::Settled(0));
        assert!(
            !choice.editable(),
            "an id a loader tests was offered as a free choice"
        );
    }

    /// A positional list computes the new element's own index.
    #[test]
    fn a_positional_list_settles_on_the_index_the_element_will_have() {
        let document = creature();
        let at = path("ItemList");
        let GffValue::List(elements) = document.gff().root.get(&at).expect("the list is there")
        else {
            unreachable!("ItemList is a list")
        };
        let length = i32::try_from(elements.len()).expect("the fixture's inventory is small");

        let choice = new_element_id(&document, &at);
        assert_eq!(
            choice,
            ElementIdChoice::Settled(length),
            "a positional id did not continue the list"
        );
        assert!(!choice.editable());
    }

    /// A value every writer emits and no loader tests is offered, not imposed.
    ///
    /// `CameraList` is declared `Unenforced(14)`: its loader walks the list by
    /// position and takes each field by label, so nothing looks at an element's
    /// id. Vanilla writes 14 anyway, which is why that is the suggestion and
    /// why it stays editable.
    ///
    /// Answered from the schema alone, so it holds whether or not this
    /// particular area carries any cameras.
    #[test]
    fn a_value_no_loader_tests_is_suggested_and_stays_editable() {
        let document = area_layout();
        let choice = new_element_id(&document, &path("CameraList"));
        assert_eq!(choice, ElementIdChoice::Suggested(14));
        assert!(
            choice.editable(),
            "an id nothing enforces was imposed on the user"
        );
    }

    /// A list in a container no view models suggests what the file itself does,
    /// so the element the user adds looks like the ones already there.
    #[test]
    fn an_unexamined_list_suggests_the_habit_of_the_file() {
        let document = untyped_with_a_list(&[7, 7, 9]);
        let choice = new_element_id(&document, &path("RakataList"));
        assert_eq!(
            choice,
            ElementIdChoice::Suggested(9),
            "the file's own last element was not what got suggested"
        );
        assert!(
            choice.editable(),
            "a list with no rule on record refused to be corrected"
        );
    }

    /// An unexamined list with nothing in it has no habit to copy, so it asks.
    #[test]
    fn an_unexamined_list_with_no_elements_has_to_ask() {
        let document = untyped_with_a_list(&[]);
        assert_eq!(
            new_element_id(&document, &path("RakataList")),
            ElementIdChoice::Ask
        );
    }

    /// A `GFF ` container holding one list, whose elements carry `ids`.
    ///
    /// Untyped on purpose: it is the shape a mod's own file takes, and it is
    /// what reaches the `Unexamined` arm, since both crates answer `None` for
    /// the generic magic.
    fn untyped_with_a_list(ids: &[i32]) -> GffDocument {
        use rakata_formats::{gff::GffLabel, Gff, GffField, GffStruct};

        let label = GffLabel::new("RakataList").expect("the test's own label fits");
        let elements = ids.iter().map(|id| GffStruct::new(*id)).collect();
        let root = GffStruct {
            struct_id: -1,
            fields: vec![GffField {
                label,
                value: GffValue::List(elements),
            }],
        };
        let bytes = rakata_formats::write_gff_to_vec(&Gff::generic(root))
            .expect("a list of empty structs encodes");
        GffDocument::open(&bytes).expect("what the writer produced, the reader reads")
    }

    /// A settled id is shown and not offered, and a choice with nothing behind
    /// it shows no number at all.
    ///
    /// The second half is the one that matters. `Ask` rendering as `0` would
    /// put a defensible-looking answer where the schema says nobody knows, and
    /// for an equipment slot that answer is a real slot.
    #[test]
    fn the_three_choices_render_differently() {
        assert_eq!(ElementIdChoice::Settled(3).shown(), Some(3));
        assert!(!ElementIdChoice::Settled(3).editable());

        assert_eq!(ElementIdChoice::Suggested(3).shown(), Some(3));
        assert!(ElementIdChoice::Suggested(3).editable());

        assert_eq!(ElementIdChoice::Ask.shown(), None);
        assert!(ElementIdChoice::Ask.editable());
    }
}
