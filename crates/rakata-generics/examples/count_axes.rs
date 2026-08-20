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
//! Everything here is derived from [`walk`].
//!
//! # Two counts, two questions
//!
//! **Positions** counts a shared child schema once per holder, which is the
//! surface a consumer sees. **Distinct entries** deduplicates by address, so
//! it counts each declaration once, which is what a migration rewrites.
//!
//! The per-view table uses distinct entries, because the migration's unit of
//! work is a declaration. A view's own total is deduplicated within that view;
//! a child schema two views share is counted in both, which is why the column
//! sums past the workspace figure. The sharing table below says by how much
//! and where, and that overlap is a migration hazard rather than an accounting
//! detail: the two views cannot be migrated independently where they meet.

use rakata_formats::gff_schema::{
    walk, AbsentDefault, FieldLife, FieldSchema, GffSchema, GffType, ReaderSubstitute,
};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Default, Debug, Clone)]
struct Tally {
    entries: usize,
    life_live: usize,
    life_dead: usize,
    life_unexamined: usize,
    stamped: usize,
    constructed: usize,
    not_a_constant: usize,
    undefined: usize,
    unanswered: usize,
    absent_unexamined: usize,
    invented: usize,
    required: usize,
    constraint: usize,
    children: usize,
    /// Findings carrying no value of their own, so the migration has to
    /// decide what the reader substitutes for each.
    needs_substitute: usize,
}

impl Tally {
    fn merge(&mut self, other: &Tally) {
        self.entries += other.entries;
        self.life_live += other.life_live;
        self.life_dead += other.life_dead;
        self.life_unexamined += other.life_unexamined;
        self.stamped += other.stamped;
        self.constructed += other.constructed;
        self.not_a_constant += other.not_a_constant;
        self.undefined += other.undefined;
        self.unanswered += other.unanswered;
        self.absent_unexamined += other.absent_unexamined;
        self.invented += other.invented;
        self.required += other.required;
        self.constraint += other.constraint;
        self.children += other.children;
        self.needs_substitute += other.needs_substitute;
    }
}

impl Tally {
    fn add(&mut self, f: &FieldSchema) {
        self.entries += 1;
        match f.life {
            FieldLife::Live(_) => self.life_live += 1,
            FieldLife::ReadOnlyDead(_) | FieldLife::WriteOnlyDead(_) => self.life_dead += 1,
            FieldLife::Unexamined => self.life_unexamined += 1,
        }
        let substitute = match f.absent {
            AbsentDefault::Stamped(..) => {
                self.stamped += 1;
                None
            }
            AbsentDefault::Constructed(..) => {
                self.constructed += 1;
                None
            }
            AbsentDefault::NotAConstant(_, sub) => {
                self.not_a_constant += 1;
                Some(sub)
            }
            AbsentDefault::Undefined(_, sub) => {
                self.undefined += 1;
                Some(sub)
            }
            AbsentDefault::Unanswered(_, sub) => {
                self.unanswered += 1;
                Some(sub)
            }
            AbsentDefault::Unexamined(sub) => {
                self.absent_unexamined += 1;
                Some(sub)
            }
        };
        if let Some(substitute) = substitute {
            self.needs_substitute += 1;
            if matches!(substitute, ReaderSubstitute::Invented(_)) {
                self.invented += 1;
            }
        }
        if f.required {
            self.required += 1;
        }
        if f.constraint.is_some() {
            self.constraint += 1;
        }
        if f.children.is_some() {
            self.children += 1;
        }
    }
}

/// What one view's schema costs a migration.
struct ViewReport {
    tally: Tally,
    positions: usize,
    /// Deepest nesting, counting the root's own fields as depth one.
    depth: usize,
    /// Every `GffType` the view declares, so a missing macro width is visible.
    types: BTreeSet<&'static str>,
}

fn survey<V: GffSchema>() -> (ViewReport, HashSet<usize>) {
    let mut tally = Tally::default();
    let mut positions = 0;
    let mut depth = 0;
    let mut types = BTreeSet::new();
    let mut seen = HashSet::new();

    for entry in walk(V::schema()) {
        positions += 1;
        depth = depth.max(entry.depth());
        if seen.insert(std::ptr::from_ref(entry.field) as usize) {
            tally.add(entry.field);
            types.insert(type_name(entry.field.expected_type));
        }
    }

    (
        ViewReport {
            tally,
            positions,
            depth,
            types,
        },
        seen,
    )
}

/// Short names, so the type column fits on a line.
fn type_name(t: GffType) -> &'static str {
    match t {
        GffType::UInt8 => "u8",
        GffType::Int8 => "i8",
        GffType::UInt16 => "u16",
        GffType::Int16 => "i16",
        GffType::UInt32 => "u32",
        GffType::Int32 => "i32",
        GffType::UInt64 => "u64",
        GffType::Int64 => "i64",
        GffType::Single => "f32",
        GffType::Double => "f64",
        GffType::String => "text",
        GffType::ResRef => "resref",
        GffType::LocalizedString => "locstring",
        GffType::Binary => "void",
        GffType::Struct => "nested",
        GffType::List => "list",
        GffType::Vector3 => "vec3",
        GffType::Vector4 => "vec4",
    }
}

fn main() {
    let mut reports: Vec<(&str, ViewReport)> = Vec::new();
    let mut reached: HashMap<usize, Vec<&str>> = HashMap::new();

    macro_rules! sweep {
        ($($v:ident),*) => {$({
            let (report, seen) = survey::<$v>();
            for addr in seen {
                reached.entry(addr).or_default().push(stringify!($v));
            }
            reports.push((stringify!($v), report));
        })*};
    }
    sweep!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);

    reports.sort_by_key(|(_, r)| std::cmp::Reverse(r.tally.entries));

    println!("Per view, distinct entries. Sorted by size, which is the migration's cost order.\n");
    println!(
        "{:<6} {:>6} {:>6} {:>5} | {:>4} {:>4} {:>5} | {:>4} {:>4} {:>4} {:>4} {:>4} {:>5} | {:>4} {:>4} {:>4} {:>4} {:>5}",
        "view", "decls", "posns", "depth",
        "live", "dead", "unex",
        "stmp", "cons", "nconst", "undef", "unans", "unex",
        "inv", "req", "con", "kids", "subs?",
    );
    for (name, r) in &reports {
        let t = &r.tally;
        println!(
            "{:<6} {:>6} {:>6} {:>5} | {:>4} {:>4} {:>5} | {:>4} {:>4} {:>6} {:>5} {:>5} {:>5} | {:>4} {:>4} {:>4} {:>4} {:>5}",
            name, t.entries, r.positions, r.depth,
            t.life_live, t.life_dead, t.life_unexamined,
            t.stamped, t.constructed, t.not_a_constant, t.undefined, t.unanswered, t.absent_unexamined,
            t.invented, t.required, t.constraint, t.children, t.needs_substitute,
        );
    }

    let mut total = Tally::default();
    for (_, r) in &reports {
        total.merge(&r.tally);
    }
    println!(
        "{:<6} {:>6} {:>6} {:>5} | {:>4} {:>4} {:>5} | {:>4} {:>4} {:>6} {:>5} {:>5} {:>5} | {:>4} {:>4} {:>4} {:>4} {:>5}",
        "TOTAL", total.entries, reports.iter().map(|(_, r)| r.positions).sum::<usize>(), "",
        total.life_live, total.life_dead, total.life_unexamined,
        total.stamped, total.constructed, total.not_a_constant, total.undefined,
        total.unanswered, total.absent_unexamined,
        total.invented, total.required, total.constraint, total.children, total.needs_substitute,
    );
    println!(
        "\n`subs?` is the column that sizes the judgement in this migration: a finding with no\nvalue of its own needs the reader's substitute decided, and `inv` says how many have one."
    );

    println!(
        "\nWidths each view declares, so a missing macro width shows up before the rewrite does.\n"
    );
    for (name, r) in &reports {
        println!(
            "{name:<6} {}",
            r.types.iter().copied().collect::<Vec<_>>().join(" ")
        );
    }

    let shared: BTreeMap<String, usize> =
        reached
            .values()
            .filter(|views| views.len() > 1)
            .fold(BTreeMap::new(), |mut acc, views| {
                *acc.entry(views.join(" + ")).or_default() += 1;
                acc
            });
    println!(
        "\nEntries reached from more than one view. Neither side can be migrated alone here.\n"
    );
    if shared.is_empty() {
        println!("  none");
    } else {
        for (pair, n) in &shared {
            println!("  {pair}: {n}");
        }
    }

    let workspace = reached.len();
    let summed: usize = reports.iter().map(|(_, r)| r.tally.entries).sum();
    println!("\nDistinct across the workspace: {workspace}");
    println!("Sum of the per-view column:    {summed}");
    println!(
        "Difference, which is the sharing above: {}",
        summed - workspace
    );
}
