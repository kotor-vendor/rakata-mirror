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

use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

mod support;
use support::{describe_legacy, describe_model, populated_variants};

/// Parses a fully-populated file, writes it back, and parses again. The two
/// typed values must agree.
macro_rules! symmetry {
    ($name:ident, $view:ty) => {
        #[test]
        fn $name() {
            for (branch, gff) in populated_variants(&describe_legacy(
                <$view as rakata_formats::gff_schema::GffSchema>::schema(),
            )) {
                let parsed = <$view>::from_gff(&gff).expect("populated schema must parse");
                let reparsed = <$view>::from_gff(&parsed.to_gff())
                    .expect("what the view writes must parse back");

                assert_eq!(
                    reparsed,
                    parsed,
                    "{} {branch}: changed across a write, a field it reads is not written back",
                    stringify!($view)
                );
            }
        }
    };
}

symmetry!(git_writes_back_what_it_reads, Git);

/// Same guard for a view whose schema is a `rakata_formats::schema::Field`
/// slice. The two macros differ only in which vocabulary they describe.
macro_rules! model_symmetry {
    ($name:ident, $view:ty) => {
        #[test]
        fn $name() {
            for (branch, gff) in populated_variants(&describe_model(
                <$view as rakata_formats::schema::HasSchema>::schema(),
            )) {
                let parsed = <$view>::from_gff(&gff).expect("populated schema must parse");
                let reparsed = <$view>::from_gff(&parsed.to_gff())
                    .expect("what the view writes must parse back");

                assert_eq!(
                    reparsed,
                    parsed,
                    "{} {branch}: changed across a write, a field it reads is not written back",
                    stringify!($view)
                );
            }
        }
    };
}

model_symmetry!(are_writes_back_what_it_reads, Are);
model_symmetry!(dlg_writes_back_what_it_reads, Dlg);
model_symmetry!(fac_writes_back_what_it_reads, Fac);
model_symmetry!(utc_writes_back_what_it_reads, Utc);
model_symmetry!(ifo_writes_back_what_it_reads, Ifo);
model_symmetry!(utd_writes_back_what_it_reads, Utd);
model_symmetry!(ute_writes_back_what_it_reads, Ute);
model_symmetry!(uti_writes_back_what_it_reads, Uti);
model_symmetry!(utm_writes_back_what_it_reads, Utm);
model_symmetry!(utp_writes_back_what_it_reads, Utp);
model_symmetry!(uts_writes_back_what_it_reads, Uts);
model_symmetry!(utt_writes_back_what_it_reads, Utt);
model_symmetry!(utw_writes_back_what_it_reads, Utw);
