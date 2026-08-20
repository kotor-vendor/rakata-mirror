//! Counts the schema axes across the fourteen generic views.
//!
//! Run with `cargo run -p rakata-generics --example count_axes`.
//!
//! # Why this is not a grep
//!
//! Four attempts to count these axes by scanning the source have produced
//! four different answers. A text scan misses a shared child schema declared
//! in one view and reached from another, and it mis-parses a `FieldSchema`
//! literal whose body contains a closing brace. Neither failure announces
//! itself: the scan returns a number either way.
//!
//! Both figures below are derived from [`walk`], and they answer different
//! questions. **Positions** counts a shared child schema once per holder,
//! which is the surface a consumer sees. **Distinct entries** deduplicates by
//! address, so it counts each declaration once, which is what a migration
//! rewrites.

use rakata_formats::gff_schema::{walk, AbsentDefault, FieldLife, FieldSchema, GffSchema};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};
use std::collections::HashSet;

#[derive(Default, Debug)]
struct Tally {
    entries: usize,
    absent_unexamined: usize,
    life_unexamined: usize,
    life_dead: usize,
    required: usize,
    constraint: usize,
}

impl Tally {
    fn add(&mut self, f: &FieldSchema) {
        self.entries += 1;
        if matches!(f.absent, AbsentDefault::Unexamined(_)) {
            self.absent_unexamined += 1;
        }
        match f.life {
            FieldLife::Unexamined => self.life_unexamined += 1,
            FieldLife::ReadOnlyDead(_) | FieldLife::WriteOnlyDead(_) => self.life_dead += 1,
            FieldLife::Live(_) => {}
        }
        if f.required {
            self.required += 1;
        }
        if f.constraint.is_some() {
            self.constraint += 1;
        }
    }
}

fn main() {
    let mut positions = Tally::default();
    let mut declarations = Tally::default();
    let mut seen: HashSet<usize> = HashSet::new();

    macro_rules! sweep {
        ($($v:ident),*) => {$(
            for e in walk(<$v as GffSchema>::schema()) {
                positions.add(e.field);
                if seen.insert(std::ptr::from_ref(e.field) as usize) {
                    declarations.add(e.field);
                }
            }
        )*};
    }
    sweep!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);

    println!("reachable positions (a shared child counted once per holder):");
    println!("  {positions:#?}");
    println!("distinct entries (deduplicated by address, one per source literal):");
    println!("  {declarations:#?}");
}
