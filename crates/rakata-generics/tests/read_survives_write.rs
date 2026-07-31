//! A field a view reads must be a field it writes back.
//!
//! Populate every field a schema names, parse it, write it, and parse again.
//! A field `from_gff` reads and `to_gff` omits comes back as its default on
//! the second parse, so the two typed values disagree. This needs no fixture
//! and no list of which fields a view models: a schema field the view ignores
//! never reaches the typed value, so it cannot differ.
//!
//! ## Why this is not a per-view unit test
//!
//! It was one, for `Utc` alone, and it built its input by iterating
//! `Utc::schema()` directly. That reaches the top level and stops, so a nested
//! field read but not written passed it, and the other thirteen views had no
//! such test at all.
//!
//! Both halves came from the same habit. `populated_gff` descends child
//! tables, so moving here fixes the depth and the coverage together, and a
//! macro over every view costs one line each.
//!
//! Distinct from [`round_trip_symmetry`](../round_trip_symmetry.rs), which
//! compares bytes through a real file. This compares typed values and needs no
//! encoder, so it isolates the read/write pair from anything the binary format
//! does.

use rakata_formats::GffValue;
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

mod support;
use support::populated_gff;

macro_rules! survives {
    ($name:ident, $view:ty) => {
        #[test]
        fn $name() {
            let populated = populated_gff::<$view>();
            let first = <$view>::from_gff(&populated).expect("a populated file must parse");
            let second = <$view>::from_gff(&first.to_gff()).expect("a rewritten file must parse");

            assert_eq!(
                first,
                second,
                "{}: a field survived the read but was lost on write",
                stringify!($view)
            );
        }
    };
}

survives!(are_writes_back_what_it_reads, Are);
survives!(dlg_writes_back_what_it_reads, Dlg);
survives!(fac_writes_back_what_it_reads, Fac);
survives!(ifo_writes_back_what_it_reads, Ifo);
survives!(utc_writes_back_what_it_reads, Utc);
survives!(utd_writes_back_what_it_reads, Utd);
survives!(ute_writes_back_what_it_reads, Ute);
survives!(uti_writes_back_what_it_reads, Uti);
survives!(utm_writes_back_what_it_reads, Utm);
survives!(utp_writes_back_what_it_reads, Utp);
survives!(uts_writes_back_what_it_reads, Uts);
survives!(utt_writes_back_what_it_reads, Utt);
survives!(utw_writes_back_what_it_reads, Utw);

/// `Git` down both sides of its `UseTemplates` dispatch.
///
/// The generic case cannot cover this view, and the first version of this
/// file did not notice. `populated_gff` fills `UseTemplates` with an
/// arbitrary non-zero, so every run parsed as static placements and the seven
/// `Saved*` types were never constructed. Removing a saved type's write
/// entirely left the test green.
///
/// Same fork, same remedy, and the second occurrence in as many guards: the
/// flag is pinned explicitly and the run asserts both forms were produced.
#[test]
fn git_writes_back_what_it_reads_down_both_branches() {
    let mut saw_static = false;
    let mut saw_saved = false;

    for use_templates in [0u8, 1] {
        let mut populated = populated_gff::<Git>();
        populated.root.fields.retain(|f| f.label != "UseTemplates");
        populated
            .root
            .push_field("UseTemplates", GffValue::UInt8(use_templates));

        let first = Git::from_gff(&populated).expect("a populated file must parse");
        if first.creatures.uses_templates() {
            saw_static = true;
        } else {
            saw_saved = true;
        }
        let second = Git::from_gff(&first.to_gff()).expect("a rewritten file must parse");

        assert_eq!(
            first, second,
            "Git: a field survived the read but was lost on write (UseTemplates={use_templates})"
        );
    }

    assert!(
        saw_static && saw_saved,
        "the dispatch produced only one form: static seen {saw_static}, saved seen {saw_saved}"
    );
}
