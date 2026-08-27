//! Path-addressed reads and edits of a loaded GFF tree.
//!
//! The point of the API is that an edit touches one field and leaves the rest
//! of the file alone, so most of these assert what did *not* change.

use std::str::FromStr;

use rakata_core::ResRef;
use rakata_formats::gff_label;
use rakata_formats::{
    read_gff_from_bytes, write_gff_to_vec, Gff, GffPath, GffPathError, GffPathParseError,
    GffPathSegment, GffStruct, GffValue,
};

fn path(text: &str) -> GffPath {
    GffPath::from_str(text).expect("test path parses")
}

/// A root with a scalar, a nested struct and a two-element list.
fn sample() -> GffStruct {
    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("Tag"), GffValue::String("original".into()));
    root.push_field(gff_label!("Count"), GffValue::UInt16(7));

    let mut nested = GffStruct::new(0);
    nested.push_field(gff_label!("Inner"), GffValue::UInt8(1));
    root.push_field(gff_label!("Nested"), GffValue::Struct(Box::new(nested)));

    let mut first = GffStruct::new(10);
    first.push_field(gff_label!("Class"), GffValue::Int32(3));
    let mut second = GffStruct::new(11);
    second.push_field(gff_label!("Class"), GffValue::Int32(4));
    root.push_field(gff_label!("ClassList"), GffValue::List(vec![first, second]));

    root
}

// -- Paths --

#[test]
fn a_path_parses_and_renders_back_to_the_same_text() {
    let text = "ClassList[0].Class";
    let parsed = path(text);
    assert_eq!(
        parsed.segments().len(),
        3,
        "field, index, field: {:?}",
        parsed.segments()
    );
    assert!(matches!(parsed.segments()[1], GffPathSegment::Index(0)));
    assert_eq!(parsed.to_string(), text);
}

#[test]
fn a_malformed_path_says_which_part_is_wrong() {
    assert!(matches!(
        GffPath::from_str("List[x]"),
        Err(GffPathParseError::BadIndex { .. })
    ));
    assert!(matches!(
        GffPath::from_str("List[0"),
        Err(GffPathParseError::UnclosedIndex { .. })
    ));
    assert!(matches!(
        GffPath::from_str("A..B"),
        Err(GffPathParseError::EmptySegment { .. })
    ));
}

// -- Reading --

#[test]
fn get_reaches_through_lists_and_nested_structs() {
    let root = sample();
    assert_eq!(
        root.get(&path("Tag")).expect("scalar"),
        &GffValue::String("original".into())
    );
    assert_eq!(
        root.get(&path("Nested.Inner")).expect("nested"),
        &GffValue::UInt8(1)
    );
    assert_eq!(
        root.get(&path("ClassList[1].Class")).expect("element"),
        &GffValue::Int32(4)
    );
}

#[test]
fn get_names_the_step_that_failed() {
    let root = sample();
    assert!(matches!(
        root.get(&path("Nope")),
        Err(GffPathError::NoSuchField { .. })
    ));
    assert!(matches!(
        root.get(&path("ClassList[9].Class")),
        Err(GffPathError::IndexOutOfRange {
            index: 9,
            len: 2,
            ..
        })
    ));
    assert!(matches!(
        root.get(&path("Tag[0]")),
        Err(GffPathError::NotAList { .. })
    ));
    assert!(matches!(
        root.get(&path("Tag.Inner")),
        Err(GffPathError::NotAStruct { .. })
    ));
}

// -- Replacing --

#[test]
fn set_replaces_in_place_and_does_not_add_a_second_copy() {
    let mut root = sample();
    let previous = root
        .set(&path("Tag"), GffValue::String("edited".into()))
        .expect("replace");

    assert_eq!(previous, GffValue::String("original".into()));

    // Asserting the read-back value alone would pass against an implementation
    // that appended, because lookup returns the first match and the first match
    // would still be the original. The count is what discriminates.
    let copies = root.fields.iter().filter(|f| f.label == "Tag").count();
    assert_eq!(copies, 1, "replace must not leave a duplicate label");
    assert_eq!(
        root.get(&path("Tag")).expect("read back"),
        &GffValue::String("edited".into())
    );
}

#[test]
fn set_refuses_a_different_type_than_the_field_holds() {
    let mut root = sample();
    let error = root
        .set(&path("Count"), GffValue::UInt32(7))
        .expect_err("WORD field must not take a DWORD");
    assert!(matches!(error, GffPathError::TypeMismatch { .. }));
    assert_eq!(
        root.get(&path("Count")).expect("unchanged"),
        &GffValue::UInt16(7),
        "a rejected set must leave the field alone"
    );
}

#[test]
fn set_refuses_a_label_that_is_not_there() {
    let mut root = sample();
    // Not an upsert: a mistyped label is an error rather than a new field.
    assert!(matches!(
        root.set(&path("Tagg"), GffValue::String("x".into())),
        Err(GffPathError::NoSuchField { .. })
    ));
    assert!(root.field("Tagg").is_none());
}

// -- Adding --

#[test]
fn insert_adds_a_field_and_refuses_one_already_there() {
    let mut root = sample();
    root.insert(&path("Nested.Extra"), GffValue::UInt8(9))
        .expect("new label");
    assert_eq!(
        root.get(&path("Nested.Extra")).expect("read back"),
        &GffValue::UInt8(9)
    );

    assert!(matches!(
        root.insert(&path("Tag"), GffValue::String("x".into())),
        Err(GffPathError::AlreadyExists { .. })
    ));
}

/// A struct holding one field stores that field's index directly; two or more
/// stores an offset into the shared index array. So adding a second field to a
/// one-field struct changes the encoded shape, and the failure would be on disk
/// rather than in memory. Round-trip through the writer to see it.
#[test]
fn growing_a_one_field_struct_survives_the_binary_round_trip() {
    let mut equipped = GffStruct::new(2);
    equipped.push_field(
        gff_label!("EquippedRes"),
        GffValue::ResRef(ResRef::new("g_a_class4001").unwrap()),
    );

    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("Equip_ItemList"), GffValue::List(vec![equipped]));
    let mut gff = Gff::new(*b"UTC ", root);

    // The transition our own writer produces: a non-droppable equipped
    // item has only EquippedRes, and marking it droppable adds the second field.
    gff.root
        .insert(&path("Equip_ItemList[0].Dropable"), GffValue::UInt8(1))
        .expect("add the second field");

    let bytes = write_gff_to_vec(&gff).expect("encode");
    let reread = read_gff_from_bytes(&bytes).expect("decode");

    assert_eq!(
        reread.root.get(&path("Equip_ItemList[0].Dropable")),
        Ok(&GffValue::UInt8(1))
    );
    assert_eq!(
        reread
            .root
            .get(&path("Equip_ItemList[0].EquippedRes"))
            .expect("the original field survives the shape change"),
        gff.root
            .get(&path("Equip_ItemList[0].EquippedRes"))
            .expect("source")
    );
}

// -- Removing --

#[test]
fn remove_takes_a_field_and_leaves_the_others() {
    let mut root = sample();
    let removed = root.remove(&path("Nested.Inner")).expect("remove");
    assert_eq!(removed, GffValue::UInt8(1));
    assert!(matches!(
        root.get(&path("Nested.Inner")),
        Err(GffPathError::NoSuchField { .. })
    ));
    assert!(root.get(&path("Tag")).is_ok(), "siblings are untouched");
}

#[test]
fn removing_an_element_leaves_the_survivors_struct_ids_alone() {
    let mut root = sample();
    root.remove(&path("ClassList[0]")).expect("remove element");

    let GffValue::List(list) = root.field("ClassList").expect("list") else {
        panic!("ClassList is a list");
    };
    assert_eq!(list.len(), 1);
    // No GFF list reads an element's struct id as a position, so removal does
    // not oblige renumbering. The survivor keeps the id it had.
    assert_eq!(list[0].struct_id, 11);
    assert_eq!(
        root.get(&path("ClassList[0].Class")).expect("shifted down"),
        &GffValue::Int32(4)
    );
}

// -- Appending elements --

#[test]
fn push_element_appends_with_the_struct_id_the_caller_chose() {
    let mut root = sample();
    let mut added = GffStruct::new(77);
    added.push_field(gff_label!("Class"), GffValue::Int32(5));

    let index = root
        .push_element(&path("ClassList"), added)
        .expect("append");
    assert_eq!(index, 2);

    let GffValue::List(list) = root.field("ClassList").expect("list") else {
        panic!("ClassList is a list");
    };
    assert_eq!(list[2].struct_id, 77, "the caller's id is written as given");
}

#[test]
fn push_element_refuses_something_that_is_not_a_list() {
    let mut root = sample();
    assert!(matches!(
        root.push_element(&path("Tag"), GffStruct::new(0)),
        Err(GffPathError::NotAList { .. })
    ));
}

// -- Element struct ids --

#[test]
fn struct_id_reads_an_element_id_that_get_cannot_reach() {
    let root = sample();
    // `get` addresses values, and an element's id is not one: a path ending in
    // an index lands on a struct rather than a `GffValue`.
    assert!(matches!(
        root.get(&path("ClassList[0]")),
        Err(GffPathError::WrongSegmentKind { .. })
    ));
    assert_eq!(root.struct_id(&path("ClassList[0]")).expect("id"), 10);
    assert_eq!(root.struct_id(&path("ClassList[1]")).expect("id"), 11);
}

#[test]
fn struct_id_refuses_a_path_that_does_not_end_at_an_element() {
    let root = sample();
    assert!(matches!(
        root.struct_id(&path("Tag")),
        Err(GffPathError::WrongSegmentKind { .. })
    ));
    assert!(matches!(
        root.struct_id(&path("ClassList[9]")),
        Err(GffPathError::IndexOutOfRange {
            index: 9,
            len: 2,
            ..
        })
    ));
}

#[test]
fn set_struct_id_returns_the_previous_id() {
    let mut root = sample();
    let previous = root.set_struct_id(&path("ClassList[0]"), 99).expect("set");
    assert_eq!(previous, 10);
    assert_eq!(
        root.struct_id(&path("ClassList[0]")).expect("read back"),
        99
    );
}

/// A UTC's equipment slot *is* the element's struct id and lives in no field,
/// so moving an item between slots is a struct-id change on an element already
/// in the list.
#[test]
fn changing_an_equipment_slot_keeps_the_element_where_it_was() {
    const BODY: i32 = 2;
    const HEAD: i32 = 1;

    let mut first = GffStruct::new(BODY);
    first.push_field(
        gff_label!("EquippedRes"),
        GffValue::ResRef(ResRef::new("g_a_class4001").unwrap()),
    );
    first.push_field(gff_label!("Dropable"), GffValue::UInt8(1));
    let mut second = GffStruct::new(16);
    second.push_field(
        gff_label!("EquippedRes"),
        GffValue::ResRef(ResRef::new("g_w_blstr").unwrap()),
    );

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("Equip_ItemList"),
        GffValue::List(vec![first, second]),
    );
    let mut gff = Gff::new(*b"UTC ", root);

    let moved = path("Equip_ItemList[0]");
    assert_eq!(
        gff.root.set_struct_id(&moved, HEAD).expect("re-equip"),
        BODY
    );

    let bytes = write_gff_to_vec(&gff).expect("encode");
    let reread = read_gff_from_bytes(&bytes).expect("decode");

    assert_eq!(
        reread.root.struct_id(&moved).expect("slot"),
        HEAD,
        "the slot change survives the round trip"
    );
    // Position is what discriminates: an implementation that removed the
    // element and pushed it back with a new id would report the right slot
    // from the wrong place, and would reorder the list under any caller
    // holding an index.
    assert_eq!(
        reread
            .root
            .get(&path("Equip_ItemList[0].EquippedRes"))
            .expect("still first"),
        &GffValue::ResRef(ResRef::new("g_a_class4001").unwrap())
    );
    assert_eq!(
        reread
            .root
            .struct_id(&path("Equip_ItemList[1]"))
            .expect("sibling"),
        16,
        "the sibling is untouched"
    );
    assert_eq!(
        reread
            .root
            .get(&path("Equip_ItemList[0].Dropable"))
            .expect("fields survive an id change"),
        &GffValue::UInt8(1)
    );
}

// -- Repeated labels --

/// The shape a vanilla `.dlg` node has: one label carried six times, all six
/// agreeing on their value, with nothing on record saying which one the engine
/// reads.
fn doubled() -> GffStruct {
    let mut node = GffStruct::new(0);
    node.push_field(gff_label!("Text"), GffValue::String("line".into()));
    for _ in 0..6 {
        node.push_field(gff_label!("SoundExists"), GffValue::UInt8(0));
    }
    node
}

#[test]
fn set_refuses_a_label_the_struct_carries_more_than_once() {
    let mut node = doubled();
    let error = node
        .set(&path("SoundExists"), GffValue::UInt8(1))
        .expect_err("six copies name no single field");

    assert!(
        matches!(&error, GffPathError::AmbiguousLabel { count: 6, label, .. } if label == "SoundExists"),
        "expected the count in the error, got {error}"
    );
    assert!(
        node.fields
            .iter()
            .filter(|field| field.label == "SoundExists")
            .all(|field| field.value == GffValue::UInt8(0)),
        "a refused set left a copy edited"
    );
}

#[test]
fn get_refuses_a_label_the_struct_carries_more_than_once() {
    let node = doubled();
    assert!(matches!(
        node.get(&path("SoundExists")),
        Err(GffPathError::AmbiguousLabel { count: 6, .. })
    ));
    // The unambiguous sibling still reads, so the refusal is about the label
    // rather than about the struct.
    assert_eq!(
        node.get(&path("Text")).expect("Text is carried once"),
        &GffValue::String("line".into())
    );
}

#[test]
fn remove_refuses_a_label_the_struct_carries_more_than_once() {
    let mut node = doubled();
    assert!(matches!(
        node.remove(&path("SoundExists")),
        Err(GffPathError::AmbiguousLabel { count: 6, .. })
    ));
    assert_eq!(
        node.fields
            .iter()
            .filter(|field| field.label == "SoundExists")
            .count(),
        6,
        "a refused remove took a copy anyway"
    );
}

/// The ambiguity is a property of the path, not of its last step, so a repeated
/// label part-way along has to fail as well. Resolving it by position would
/// pick which subtree the whole rest of the edit lands in.
#[test]
fn an_ambiguous_step_part_way_along_a_path_fails() {
    let mut root = GffStruct::new(-1);
    let mut first = GffStruct::new(0);
    first.push_field(gff_label!("Inner"), GffValue::UInt8(1));
    let mut second = GffStruct::new(0);
    second.push_field(gff_label!("Inner"), GffValue::UInt8(2));
    root.push_field(gff_label!("Nested"), GffValue::Struct(Box::new(first)));
    root.push_field(gff_label!("Nested"), GffValue::Struct(Box::new(second)));

    let error = root
        .set(&path("Nested.Inner"), GffValue::UInt8(9))
        .expect_err("the first step is ambiguous");
    assert!(
        matches!(&error, GffPathError::AmbiguousLabel { count: 2, label, .. } if label == "Nested"),
        "the error should name the ambiguous step, got {error}"
    );
    assert!(matches!(
        root.get(&path("Nested.Inner")),
        Err(GffPathError::AmbiguousLabel { count: 2, .. })
    ));
}

/// `insert` was already the one operation that could not be fooled by a
/// repeated label, and it stays that way: it refuses on the first copy without
/// needing to count them.
#[test]
fn insert_still_reports_a_repeated_label_as_already_there() {
    let mut node = doubled();
    assert!(matches!(
        node.insert(&path("SoundExists"), GffValue::UInt8(1)),
        Err(GffPathError::AlreadyExists { .. })
    ));
}

/// Every descendant of a path sorts contiguously after it, with nothing able to
/// sort between an ancestor and its own subtree.
///
/// The property a change map is queried by: "does any field under this
/// container have an unsaved change" is `range(prefix..)` and one
/// `starts_with` on the first entry, rather than a scan. Asserted here because
/// two panels are about to depend on it and nothing else states it.
///
/// The case that matters is `Foo` against `FooBar`. A string prefix match
/// would call `FooBar` a descendant of `Foo`, since `"FooBar".starts_with(
/// "Foo")`. Ordering over segments does not, and it also has to keep `FooBar`
/// from sorting *between* `Foo` and `Foo.Bar`, which is what would break the
/// range query rather than merely the predicate.
#[test]
fn a_paths_descendants_sort_contiguously_after_it() {
    use std::collections::BTreeMap;

    let mut map: BTreeMap<GffPath, ()> = BTreeMap::new();
    for text in [
        "Alpha",
        "Foo",
        "Foo.Bar",
        "Foo.Bar.Deep",
        "Foo[0].Bar",
        "Foo[1].Bar",
        "FooBar",
        "FooBar.Inner",
        "Zeta",
    ] {
        map.insert(path(text), ());
    }

    let prefix = path("Foo");
    let under: Vec<String> = map
        .range(prefix.clone()..)
        .take_while(|(candidate, _)| candidate.starts_with(&prefix))
        .map(|(candidate, _)| candidate.to_string())
        .collect();

    assert_eq!(
        under,
        ["Foo", "Foo.Bar", "Foo.Bar.Deep", "Foo[0].Bar", "Foo[1].Bar"],
        "the range either stopped early or swept in a sibling"
    );

    // The sibling a string prefix would have claimed is outside the range, and
    // it sorts after the whole subtree rather than into the middle of it.
    let order: Vec<String> = map.keys().map(GffPath::to_string).collect();
    let foo = order.iter().position(|p| p == "Foo").expect("Foo is in");
    let foobar = order
        .iter()
        .position(|p| p == "FooBar")
        .expect("FooBar is in");
    let deepest = order
        .iter()
        .position(|p| p == "Foo[1].Bar")
        .expect("the last descendant is in");
    assert!(
        foo < deepest && deepest < foobar,
        "FooBar sorted into Foo's subtree: {order:?}"
    );
}

/// `starts_with` compares segments, so a label that merely begins the same way
/// is not a descendant.
///
/// The predicate half of the ordering property above. `Foo` against `FooBar` is
/// the case: text would say yes, because `"FooBar".starts_with("Foo")`, and a
/// tree deciding what a collapsed node hides would hide the wrong rows.
#[test]
fn a_prefix_is_matched_by_whole_segments_rather_than_by_text() {
    let under = |path: &str, prefix: &str| self::path(path).starts_with(&self::path(prefix));

    assert!(under("Foo.Bar", "Foo"));
    assert!(under("Foo[0].Bar", "Foo"));
    assert!(
        !under("FooBar", "Foo"),
        "a sibling sharing a text prefix was called a descendant"
    );
    assert!(
        !under("FooBar.Inner", "Foo"),
        "a sibling's own subtree was swept in with it"
    );

    // Reflexive, matching the slice method behind it. A caller wanting proper
    // descendants excludes equality itself, which is what lets a collapsed
    // node keep drawing its own row.
    assert!(under("Foo.Bar", "Foo.Bar"));

    // An index is a segment like any other, so one path is not under another
    // that indexes differently.
    assert!(!under("Foo[1].Bar", "Foo[0]"));
    assert!(under("Foo[1].Bar", "Foo[1]"));

    // Everything is under the root. The root is `GffPath::default()` rather
    // than a parse of `""`, which is refused: an address written down has to
    // name something.
    let root = GffPath::default();
    assert!(path("Foo.Bar").starts_with(&root));
    assert!(root.starts_with(&root));
    assert!(!root.starts_with(&path("Foo")));
}
