//! Every copy of a label must say the same thing about it, or be listed here.
//!
//! A label appearing in more than one schema is the same engine field seen
//! from more than one place: `Tag` on a door blueprint and on a door
//! placement, `Dropable` on three kinds of container. Nothing made those
//! copies agree, and the ones that disagreed did so silently. `Repos_Posy`
//! was written under a spelling nothing reads for as long as it took a corpus
//! sweep to notice.
//!
//! This pins the ones that agree today and enumerates the ones that do not.
//! It is drift protection rather than a claim that agreement is correct: two
//! copies can be wrong together, which is why the absent-field guard compares
//! against pages instead. What this catches is one copy moving alone.
//!
//! ## An unexamined copy has no opinion
//!
//! `Unexamined` and `Unanswered` mean nobody has looked, so a copy carrying
//! one is skipped rather than counted as disagreeing. Without that, the
//! audit's own progress reads as a modelling conflict: the first measurement
//! reported 198 divergences, of which 140 were a populated blueprint beside
//! an unpopulated saved form.
//!
//! ## Four states, and the middle two are the finding
//!
//! Labels with several copies land in one of four states, and the counts are
//! asserted below rather than described here so they cannot go stale.
//!
//! - **agree** - two or more examined copies, all saying the same thing.
//!   These are what the pin actually holds.
//! - **unopposed** - exactly one examined copy. Nothing contradicts it
//!   because nothing else has an opinion, and pinning it would assert
//!   something no one checked. An earlier version of this counted these as
//!   agreement and would have locked in 117 unverified rows.
//! - **none examined** - no copy has an opinion at all. Named in
//!   [`NONE_EXAMINED`] rather than counted.
//! - **divergent** - listed in [`DIVERGENT`] with what differs and why.
//!
//! ## Diverging and constraining sharing are not the same question
//!
//! A row lands in [`DIVERGENT`] when the copies' answers differ as written,
//! and an answer carries two things: what the default is, and where it comes
//! from. Only the first constrains sharing. `Constructed(UInt8(0))` beside
//! `Stamped(UInt8(0))` is two copies agreeing on zero and disagreeing about
//! provenance, and a shared reader returning zero is right for both.
//!
//! So every row also records [`Constrains`], measured rather than declared.
//! The mechanism-only rows are the two bulk tails, a blueprint whose fields
//! are constructed and carried over beside one whose are unconditional
//! literals, and seven of them had been sitting with no attributed mechanism
//! because nobody had separated the two halves of the answer.
//!
//! The middle two are a coverage finding, not a queue. They drain on their
//! own: examining a silent copy moves its label into agree or into the
//! exception list, whichever it turns out to be.
//!
//! ## Scope, which is not the same as the extraction question
//!
//! This compares every copy everywhere, which is right for drift. It is too
//! strict for deciding whether a shared block can be extracted, because a
//! label diverging at a mount that does not use the block says nothing about
//! that block's own consumers. `OnHeartbeat` diverges here only because an
//! area effect writes it and never reads it back, while every consumer of the
//! shared script block agrees. Ask the extraction question against the
//! block's consumer set; ask this one against everything.

use std::collections::{BTreeMap, BTreeSet};

use rakata_formats::gff_schema::{walk, AbsentDefault, FieldLife, FieldSchema, GffSchema};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// Which of a schema entry's two answers the copies disagree about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// Same liveness, different absent-value.
    Absent,
    /// Same absent-value, different liveness.
    Life,
    /// Both.
    Both,
}

/// Whether a divergence actually constrains sharing the field.
///
/// A pair recorded as differing on the absent axis may differ only in how
/// the default arises. `Constructed(UInt8(0))` beside `Stamped(UInt8(0))` is
/// two copies of the same answer with different provenance, and a shared
/// read fallback that returns zero satisfies both. Carry-over versus stamp
/// is real engine behaviour and belongs in the schema; it is not a reason to
/// keep two readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Constrains {
    /// The copies name different values, or disagree about liveness. A
    /// shared block would have to pick one, so the divergence is binding.
    Sharing,
    /// Every copy names the same value and the same liveness. Only the
    /// provenance moved.
    MechanismOnly,
}

/// One label whose copies do not agree, and what is known about why.
struct Divergence {
    label: &'static str,
    gff_type: &'static str,
    axis: Axis,
    constrains: Constrains,
    /// Why the copies differ. Several rows share a mechanism and say so in
    /// the same words; a row nobody has attributed says that instead of
    /// guessing, because an unsupported reason here is worse than none.
    reason: &'static str,
}

/// Every label whose copies disagree, keyed by name and GFF type.
///
/// Name and type together, because a shared name is not a shared field:
/// `Active` is a `BYTE` flag on sounds and a `CResRef` script on dialogue
/// nodes, and comparing those would report a conflict between two unrelated
/// fields.
const DIVERGENT: &[Divergence] = &[
    Divergence {
        label: "Animation",
        gff_type: "INT",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "AutoRemoveKey",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "the lock group carries over on doors and stamps on placeables",
    },
    Divergence {
        label: "CameraID",
        gff_type: "INT",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "CloseLockDC",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "one copy constructs the value and carries it over where another stamps the same literal; measured identical on every copy",
    },
    Divergence {
        label: "Conversation",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "one copy constructs the value and carries it over where another stamps the same literal; measured identical on every copy",
    },
    Divergence {
        label: "Creature List",
        gff_type: "List",
        axis: Axis::Life,
        constrains: Constrains::Sharing,
        reason: "one label in two containers holding different things: GIT's is the area placement list, IFO's the party members not in the active area. Only the IFO read has been traced, so GIT's copy is unexamined rather than known dead",
    },
    Divergence {
        label: "CreatorId",
        gff_type: "DWORD",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "Description",
        gff_type: "CExoLocString",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "one copy constructs the value and carries it over where another stamps the same literal; measured identical on every copy",
    },
    Divergence {
        label: "DisarmDC",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "the trap block's constructor arms doors and leaves triggers and placeables stamped, which is the per-consumer default `seed` exists for",
    },
    Divergence {
        label: "Dropable",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "Faction",
        gff_type: "DWORD",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "Fort",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "saving throws carry over on one consumer and stamp on the other",
    },
    Divergence {
        label: "HP",
        gff_type: "SHORT",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "KeyRequired",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "the lock group carries over on doors and stamps on placeables",
    },
    Divergence {
        label: "LastEntered",
        gff_type: "DWORD",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "LastLeft",
        gff_type: "DWORD",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "LocalizedName",
        gff_type: "CExoLocString",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "one copy constructs the value and carries it over where another stamps the same literal; measured identical on every copy",
    },
    Divergence {
        label: "Locked",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "the lock group carries over on doors and stamps on placeables",
    },
    Divergence {
        label: "OnClosed",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnDamaged",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnDeath",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnDialog",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnDisarm",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnLock",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnMeleeAttacked",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnOpen",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnSpellCastAt",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnTrapTriggered",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnUnlock",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OpenLockDC",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "the lock group carries over on doors and stamps on placeables",
    },
    Divergence {
        label: "PartyInteract",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "one copy constructs the value and carries it over where another stamps the same literal; measured identical on every copy",
    },
    Divergence {
        label: "Portrait",
        gff_type: "CResRef",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "one copy constructs the value and carries it over where another stamps the same literal; measured identical on every copy",
    },
    Divergence {
        label: "Ref",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "saving throws carry over on one consumer and stamp on the other",
    },
    Divergence {
        label: "Static",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "Tag",
        gff_type: "CExoString",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "one copy constructs the value and carries it over where another stamps the same literal; measured identical on every copy",
    },
    Divergence {
        label: "TrapDetectable",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "the trap block's constructor arms doors and leaves triggers and placeables stamped, which is the per-consumer default `seed` exists for",
    },
    Divergence {
        label: "TrapDetectDC",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "the trap block's constructor arms doors and leaves triggers and placeables stamped, which is the per-consumer default `seed` exists for",
    },
    Divergence {
        label: "TrapDisarmable",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "the trap block's constructor arms doors and leaves triggers and placeables stamped, which is the per-consumer default `seed` exists for",
    },
    Divergence {
        label: "TrapFlag",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "the trap block's constructor arms doors and leaves triggers and placeables stamped, which is the per-consumer default `seed` exists for",
    },
    Divergence {
        label: "TrapOneShot",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "the trap block's constructor arms doors and leaves triggers and placeables stamped, which is the per-consumer default `seed` exists for",
    },
    Divergence {
        label: "Useable",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "copies disagree; the divergence has not been attributed to a mechanism",
    },
    Divergence {
        label: "Will",
        gff_type: "BYTE",
        axis: Axis::Absent,
        constrains: Constrains::MechanismOnly,
        reason: "saving throws carry over on one consumer and stamp on the other",
    },
    Divergence {
        label: "XPosition",
        gff_type: "FLOAT",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "placement is read against the object's own current value on some types and stamped from a literal on others",
    },
    Divergence {
        label: "YPosition",
        gff_type: "FLOAT",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "placement is read against the object's own current value on some types and stamped from a literal on others",
    },
    Divergence {
        label: "ZPosition",
        gff_type: "FLOAT",
        axis: Axis::Absent,
        constrains: Constrains::Sharing,
        reason: "placement is read against the object's own current value on some types and stamped from a literal on others",
    },
    Divergence {
        label: "Infinite",
        gff_type: "BYTE",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "live on the store path alone, the opposite direction from Repos_Pos* in the same table",
    },
    Divergence {
        label: "LoadScreenID",
        gff_type: "WORD",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "live on one type and read-only dead on another, per that type's own loader",
    },
    Divergence {
        label: "OnHeartbeat",
        gff_type: "CResRef",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "OnUserDefined",
        gff_type: "CResRef",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "script slots are seeded per consumer: doors seed fifteen with the literal `default`, triggers seven, placeables none",
    },
    Divergence {
        label: "Repos_PosX",
        gff_type: "WORD",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "live on the placeable path alone; the creature and store loaders never read them",
    },
    Divergence {
        label: "Repos_Posy",
        gff_type: "WORD",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "live on the placeable path alone; the creature and store loaders never read them",
    },
    Divergence {
        label: "StealthXPEnabled",
        gff_type: "BYTE",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "the ARE side is examined and the GIT AreaProperties side is marked dead as a block, which is either a per-mount fact or a block marked once",
    },
    Divergence {
        label: "StealthXPLoss",
        gff_type: "DWORD",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "the ARE side is examined and the GIT AreaProperties side is marked dead as a block, which is either a per-mount fact or a block marked once",
    },
    Divergence {
        label: "SunFogColor",
        gff_type: "DWORD",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "the ARE side is examined and the GIT AreaProperties side is marked dead as a block, which is either a per-mount fact or a block marked once",
    },
    Divergence {
        label: "TextureVar",
        gff_type: "BYTE",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "live on one type and read-only dead on another, per that type's own loader",
    },
    Divergence {
        label: "TransPendCurrID",
        gff_type: "BYTE",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "the ARE side is examined and the GIT AreaProperties side is marked dead as a block, which is either a per-mount fact or a block marked once",
    },
    Divergence {
        label: "TransPending",
        gff_type: "BYTE",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "the ARE side is examined and the GIT AreaProperties side is marked dead as a block, which is either a per-mount fact or a block marked once",
    },
    Divergence {
        label: "TransPendNextID",
        gff_type: "BYTE",
        axis: Axis::Both,
        constrains: Constrains::Sharing,
        reason: "the ARE side is examined and the GIT AreaProperties side is marked dead as a block, which is either a per-mount fact or a block marked once",
    },
    Divergence {
        label: "StealthXPCurrent",
        gff_type: "DWORD",
        axis: Axis::Life,
        constrains: Constrains::Sharing,
        reason: "the ARE side is examined and the GIT AreaProperties side is marked dead as a block, which is either a per-mount fact or a block marked once",
    },
];

/// Labels with several copies where exactly one has been examined.
///
/// Not pinned, because nothing has contradicted the single opinion and
/// asserting it would record an unverified claim as a checked one.
///
/// This count grows for two opposite reasons and the assertion below cannot
/// tell them apart. A schema gaining a copy nobody looked at is drift. The
/// *first* copy of a previously-silent label being examined is progress, and it
/// necessarily moves that label out of [`NONE_EXAMINED`] and into this bucket.
/// So a failure here is a prompt to check which happened, not a verdict that
/// something went wrong. Raising it alongside a deletion from `NONE_EXAMINED`
/// is the progress case.
const UNOPPOSED: usize = 112;

/// Labels with several copies and no opinion on any of them.
///
/// Named rather than counted, because the total hides that they are mostly
/// three coherent groups rather than a scatter: mini-game sub-structures
/// (`Bullet`, `Gun_Banks`, `Models`, `Sounds`, `Track`, `Num_Loops`,
/// `Sphere_Radius`, `RotatingModel`), geometry vertices and spawn points
/// (`X`, `Y`, `Z`, `PointX`, `PointY`, `PointZ`, `Orientation`), and creature
/// sub-tables (`ClassList`, `Class`, `ClassLevel`, `Feat`, `Spell`, `Race`,
/// `Rank`, `Equip_ItemList`). A group is one reading session, not forty-four.
///
/// Keyed by label and GFF type, matching [`gather`].
const NONE_EXAMINED: &[&str] = &[
    "AnimList:List",
    "Animation:WORD",
    "Appearance:DWORD",
    "Bullet:Struct",
    "Class:INT",
    "ClassLevel:SHORT",
    "ClassList:List",
    "Commandable:BYTE",
    "Cost:DWORD",
    "Equip_ItemList:List",
    "Feat:WORD",
    "GroundPile:BYTE",
    "Gun_Banks:List",
    "HighlightHeight:FLOAT",
    "Hit_Points:DWORD",
    "IsChild:BYTE",
    "IsPC:BYTE",
    "LinkComment:CExoString",
    "Max_HPs:DWORD",
    "Model:CResRef",
    "Models:List",
    "Num_Loops:INT",
    "Orientation:FLOAT",
    "Participant:CExoString",
    "PointX:FLOAT",
    "PointY:FLOAT",
    "PointZ:FLOAT",
    "Race:BYTE",
    "Rank:BYTE",
    "ResRef:CResRef",
    "RotatingModel:BYTE",
    "Script:CResRef",
    "Scripts:Struct",
    "Sound:CResRef",
    "Sounds:List",
    "Sounds:Struct",
    "Spell:WORD",
    "Sphere_Radius:FLOAT",
    "Text:CExoLocString",
    "Track:CResRef",
    "X:FLOAT",
    "Y:FLOAT",
    "Z:FLOAT",
];

fn life_kind(life: &FieldLife) -> &'static str {
    match life {
        FieldLife::Live(_) => "live",
        FieldLife::Unexamined => "unexamined",
        FieldLife::ReadOnlyDead(_) => "read-dead",
        FieldLife::WriteOnlyDead(_) => "write-dead",
    }
}

fn absent_kind(absent: &AbsentDefault) -> Option<String> {
    let (provenance, value) = absent_parts(absent)?;
    Some(format!("{provenance}({value})"))
}

/// Splits an answer into where the default comes from and what it is.
///
/// The two move independently, and only the second constrains sharing. A
/// variant carrying no literal reports `<none>`, which never compares equal
/// to a real value, so `NotAConstant` beside a stamped zero stays a
/// divergence that binds.
fn absent_parts(absent: &AbsentDefault) -> Option<(&'static str, String)> {
    match absent {
        AbsentDefault::Stamped(value, _) => Some(("stamped", format!("{value:?}"))),
        AbsentDefault::Constructed(value, _) => Some(("constructed", format!("{value:?}"))),
        AbsentDefault::NotAConstant(_) => Some(("not-a-constant", "<none>".into())),
        AbsentDefault::Undefined(_) => Some(("undefined", "<none>".into())),
        // No opinion rather than a distinct answer.
        AbsentDefault::Unanswered(_) | AbsentDefault::Unexamined => None,
    }
}

type Copies = Vec<(&'static str, String, String, String)>;

fn gather() -> BTreeMap<String, Copies> {
    let mut out: BTreeMap<String, Copies> = BTreeMap::new();
    fn add(view: &'static str, schema: &'static [FieldSchema], out: &mut BTreeMap<String, Copies>) {
        for entry in walk(schema) {
            let leaf = entry.path.last().expect("every path has a leaf");
            let key = format!("{leaf}:{}", entry.field.expected_type.name());
            let Some(absent) = absent_kind(&entry.field.absent) else {
                out.entry(key).or_default();
                continue;
            };
            let value = absent_parts(&entry.field.absent)
                .expect("absent_kind returned Some, so the parts are present")
                .1;
            out.entry(key).or_default().push((
                life_kind(&entry.field.life),
                absent,
                value,
                format!("{view}.{}", entry.path_string()),
            ));
        }
    }
    macro_rules! all { ($($t:ty),+) => { $( add(stringify!($t), <$t>::schema(), &mut out); )+ }; }
    all!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);
    out
}

/// Counts how many schema entries share each label, ignoring their answers.
fn copy_counts() -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    fn add(schema: &'static [FieldSchema], out: &mut BTreeMap<String, usize>) {
        for entry in walk(schema) {
            let leaf = entry.path.last().expect("every path has a leaf");
            *out.entry(format!("{leaf}:{}", entry.field.expected_type.name()))
                .or_default() += 1;
        }
    }
    macro_rules! all { ($($t:ty),+) => { $( add(<$t>::schema(), &mut out); )+ }; }
    all!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);
    out
}

#[test]
fn every_divergence_is_listed_and_every_listing_still_diverges() {
    let voiced = gather();
    let counts = copy_counts();
    let (mut unlisted, mut stale, mut wrong_axis) = (Vec::new(), Vec::new(), Vec::new());
    let mut wrong_constraint = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();

    for (key, copies) in &voiced {
        if counts.get(key).copied().unwrap_or(0) < 2 || copies.len() < 2 {
            continue;
        }
        let lives: BTreeSet<_> = copies.iter().map(|(life, _, _, _)| *life).collect();
        let absents: BTreeSet<_> = copies
            .iter()
            .map(|(_, absent, _, _)| absent.as_str())
            .collect();
        let label = key.split(':').next().expect("the key carries a label");
        let differs = lives.len() > 1 || absents.len() > 1;
        if differs {
            seen.insert(label);
            let measured = match (lives.len() > 1, absents.len() > 1) {
                (true, true) => Axis::Both,
                (true, false) => Axis::Life,
                _ => Axis::Absent,
            };
            // Whether the divergence binds is measured here rather than
            // taken from the row, so a recorded classification that stops
            // matching the schema fails instead of quietly misdescribing it.
            let values: BTreeSet<_> = copies
                .iter()
                .map(|(_, _, value, _)| value.as_str())
                .collect();
            let measured_constraint = if lives.len() == 1 && values.len() == 1 {
                Constrains::MechanismOnly
            } else {
                Constrains::Sharing
            };
            match DIVERGENT.iter().find(|row| row.label == label) {
                None => {
                    let detail: Vec<&str> =
                        copies.iter().map(|(_, _, _, path)| path.as_str()).collect();
                    unlisted.push(format!("  {key}: {}", detail.join(", ")));
                }
                // A row that starts also disagreeing about liveness is a
                // different finding from one that only disagreed about a
                // default, and the recorded reason stops describing it.
                Some(row) if row.axis != measured => wrong_axis.push(format!(
                    "  {key}: recorded {:?}, measured {measured:?} -- \"{}\"",
                    row.axis, row.reason
                )),
                Some(row) if row.constrains != measured_constraint => {
                    wrong_constraint.push(format!(
                        "  {key}: recorded {:?}, measured {measured_constraint:?} -- \"{}\"",
                        row.constrains, row.reason
                    ));
                }
                Some(_) => {}
            }
        }
    }
    for row in DIVERGENT {
        if !seen.contains(row.label) {
            stale.push(format!(
                "  {}:{} -- \"{}\"",
                row.label, row.gff_type, row.reason
            ));
        }
    }

    assert!(
        unlisted.is_empty(),
        "{} label(s) whose copies disagree and are not listed. One copy of a \
         field moving on its own is how a writer ends up emitting something \
         nothing reads:\n{}",
        unlisted.len(),
        unlisted.join("\n")
    );
    assert!(
        wrong_axis.is_empty(),
        "{} listed label(s) now disagree on a different axis than recorded, so \
         the reason on the row no longer describes what differs:\n{}",
        wrong_axis.len(),
        wrong_axis.join("\n")
    );
    assert!(
        wrong_constraint.is_empty(),
        "{} listed label(s) are classified wrongly about whether the divergence \
         constrains sharing. A row marked mechanism-only whose copies now name \
         different values would wave through a block that has to pick one:\n{}",
        wrong_constraint.len(),
        wrong_constraint.join("\n")
    );
    assert!(
        stale.is_empty(),
        "{} listed label(s) whose copies now agree. Leaving the row behind \
         hides the next real divergence on that label:\n{}",
        stale.len(),
        stale.join("\n")
    );
}

#[test]
fn the_unchecked_buckets_do_not_grow() {
    let voiced = gather();
    let counts = copy_counts();
    let mut unopposed = 0;
    let mut none: BTreeSet<&str> = BTreeSet::new();
    for (key, copies) in &voiced {
        if counts.get(key).copied().unwrap_or(0) < 2 {
            continue;
        }
        match copies.len() {
            0 => {
                none.insert(key.as_str());
            }
            1 => unopposed += 1,
            _ => {}
        }
    }
    // A ceiling rather than a floor, and the direction matters. These shrink
    // when somebody examines a silent copy, which is progress and must not
    // fail. They grow when a schema gains a copy nobody looked at, which is
    // the drift worth catching.
    assert!(
        unopposed <= UNOPPOSED,
        "{unopposed} labels have exactly one examined copy, up from {UNOPPOSED}. \
         A new copy nobody examined is a claim waiting to be made by accident."
    );
    let expected: BTreeSet<&str> = NONE_EXAMINED.iter().copied().collect();
    let added: Vec<&str> = none.difference(&expected).copied().collect();
    let examined: Vec<&str> = expected.difference(&none).copied().collect();
    // Growing is drift and fails. Shrinking is somebody having examined a
    // silent copy, which is progress, but the list still has to be edited so
    // it never claims a label nobody looked at is still unexamined.
    assert!(
        added.is_empty(),
        "{} label(s) now have several copies and no opinion on any, and are not \
         listed. A new copy nobody examined is a claim waiting to be made by \
         accident:\n  {}",
        added.len(),
        added.join("\n  ")
    );
    assert!(
        examined.is_empty(),
        "{} listed label(s) now have an examined copy. Leaving them listed \
         reports settled work as outstanding:\n  {}",
        examined.len(),
        examined.join("\n  ")
    );
}

#[test]
fn a_shared_name_with_a_different_type_is_not_a_shared_field() {
    // The keying decision, held in place. `Active` is a byte flag on sounds
    // and encounters and a script resref on dialogue links; treating those as
    // one field reports a conflict between two unrelated things.
    let voiced = gather();
    assert!(voiced.contains_key("Active:BYTE"));
    assert!(voiced.contains_key("Active:CResRef"));
}
