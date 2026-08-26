//! Every address the walk produces, resolved back through the resolver.
//!
//! # Why this shape rather than a node count
//!
//! A walk and a resolver can disagree about nesting and both look fine on
//! their own: the walk yields plausible paths, `get` answers plausible values,
//! and nothing compares the two. Counting nodes would not catch it, because a
//! walk that mislabels a nested struct still yields the right number of them.
//!
//! So the assertion is a round trip. Take each `(path, value)` the walk hands
//! back, resolve the path, and require the resolver to arrive at the same
//! value. That fails loudly the moment the two stop meaning the same thing by
//! an address.

use std::str::FromStr;

use rakata_formats::{
    gff_label, read_gff_from_bytes, Gff, GffPath, GffPathError, GffStruct, GffValue,
};

/// Committed files spanning the three shapes that go wrong: struct-typed
/// fields, lists of structs, and lists nested inside list elements.
const FIXTURES: [&str; 8] = [
    "test.gff",
    "test.are",
    "test.git",
    "test.utc",
    "test.uti",
    "test.utt",
    "test.utw",
    "k1_same_git_test.git",
];

fn fixture(name: &str) -> Gff {
    let path =
        std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures")).join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
    read_gff_from_bytes(&bytes).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The binding requirement: an address the walk produces is an address the
/// resolver agrees with.
#[test]
fn every_path_the_walk_yields_resolves_to_the_value_it_was_yielded_with() {
    let mut through_a_list = 0;
    for name in FIXTURES {
        let gff = fixture(name);
        let mut here = 0;
        for (path, value) in gff.root.walk() {
            let found = gff
                .root
                .get(&path)
                .unwrap_or_else(|error| panic!("{name}: `{path}` does not resolve: {error}"));
            assert_eq!(found, value, "{name}: `{path}` resolves elsewhere");
            here += 1;
            through_a_list += usize::from(path.to_string().contains('['));
        }
        // Arrival, read off the tree rather than off a number picked here. A
        // walk that yielded the root's own fields and stopped would satisfy
        // every assertion above, because a top-level path resolves trivially.
        //
        // Two-sided, because the fixtures are not all nested: `test.utt` is a
        // flat template and has to walk to exactly its own fields.
        let nests = gff.root.fields.iter().any(|field| match &field.value {
            GffValue::Struct(_) => true,
            GffValue::List(elements) => !elements.is_empty(),
            // Every other value is a leaf; only these two have anything under
            // them for the walk to reach.
            _ => false,
        });
        let root_fields = gff.root.fields.len();
        if nests {
            assert!(
                here > root_fields,
                "{name}: {here} values for {root_fields} root fields, so nothing \
                 was descended into"
            );
        } else {
            assert_eq!(
                here, root_fields,
                "{name} is flat, so the walk should reach its fields and no more"
            );
        }
    }
    // Descending into a struct is one thing and indexing a list is another,
    // and the second is where a hand-rolled walk goes wrong.
    assert!(
        through_a_list > 0,
        "no fixture put the walk through a list, so the harder half went \
         untested"
    );
}

/// Depth first, in the order the file holds its fields: a struct before what
/// is inside it, a list before its elements, and elements in list order.
#[test]
fn the_order_is_the_one_the_file_is_laid_out_in() {
    let mut inner = GffStruct::new(0);
    inner.push_field(gff_label!("Deep"), GffValue::UInt8(1));

    let mut first = GffStruct::new(10);
    first.push_field(gff_label!("Which"), GffValue::Int32(0));
    let mut second = GffStruct::new(11);
    second.push_field(gff_label!("Which"), GffValue::Int32(1));

    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("Tag"), GffValue::String("t".into()));
    root.push_field(gff_label!("Nested"), GffValue::Struct(Box::new(inner)));
    root.push_field(gff_label!("List"), GffValue::List(vec![first, second]));
    root.push_field(gff_label!("Last"), GffValue::UInt8(9));

    let seen: Vec<String> = root.walk().map(|(path, _)| path.to_string()).collect();
    assert_eq!(
        seen,
        [
            "Tag",
            "Nested",
            "Nested.Deep",
            "List",
            "List[0].Which",
            "List[1].Which",
            "Last",
        ]
    );
}

/// A path ending at a list element names a struct rather than a value, which
/// `get` refuses. The walk producing one would break the round trip above for
/// every list in the corpus, so it produces none.
#[test]
fn no_path_stops_at_a_list_element() {
    let gff = fixture("test.git");
    let mut lists = 0;
    for (path, value) in gff.root.walk() {
        assert!(
            !path.to_string().ends_with(']'),
            "`{path}` names an element rather than a field"
        );
        lists += usize::from(matches!(value, GffValue::List(items) if !items.is_empty()));
    }
    assert!(lists > 0, "no non-empty list, so the claim went untested");
}

/// One label carried twice, which vanilla dialogue does six times over per
/// node. Both copies are yielded, since dropping one would misreport the file,
/// and the shared address resolves to neither.
#[test]
fn a_repeated_label_is_yielded_in_full_and_addresses_nothing() {
    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("SoundExists"), GffValue::UInt8(0));
    root.push_field(gff_label!("SoundExists"), GffValue::UInt8(1));
    root.push_field(gff_label!("Tag"), GffValue::String("t".into()));

    let walked: Vec<(String, &GffValue)> = root
        .walk()
        .map(|(path, value)| (path.to_string(), value))
        .collect();
    assert_eq!(
        walked.len(),
        3,
        "a copy was dropped, so the walk misreports the file"
    );
    assert_eq!(walked[0].0, walked[1].0, "the two share one address");
    assert_ne!(walked[0].1, walked[1].1, "and they are different values");

    // The documented consequence, asserted rather than left to a reader: the
    // shared address is refused rather than answered with the first copy.
    let ambiguous = GffPath::from_str("SoundExists").expect("an address");
    assert!(matches!(
        root.get(&ambiguous),
        Err(GffPathError::AmbiguousLabel { .. })
    ));
    // The neighbour is unaffected, so the refusal is about the label rather
    // than about the struct carrying one.
    assert!(root
        .get(&GffPath::from_str("Tag").expect("an address"))
        .is_ok());
}

/// A struct with no fields walks to nothing rather than to itself. There is no
/// value at the root to yield, and `get` has no address that would name one.
#[test]
fn an_empty_struct_yields_nothing() {
    assert_eq!(GffStruct::new(0).walk().count(), 0);

    // Nor does an empty list contribute anything beyond the list itself.
    let mut root = GffStruct::new(0);
    root.push_field(gff_label!("Empty"), GffValue::List(Vec::new()));
    let seen: Vec<String> = root.walk().map(|(path, _)| path.to_string()).collect();
    assert_eq!(seen, ["Empty"]);
}
