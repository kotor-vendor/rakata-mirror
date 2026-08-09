//! Schema paths the typed views do not carry.
//!
//! Every view's schema enumerates what the *engine* reads. What a view's Rust
//! struct models is a subset of that, and the gap is not visible from either
//! side on its own: a `from_gff` that never looks at a label and a `to_gff`
//! that never emits one look exactly like a field the file did not have.
//!
//! [`NOT_CARRIED`](crate::coverage::NOT_CARRIED) is that gap, written down. It
//! exists because the absent-field audit read pages faster than the views grew
//! fields, so a documented engine default can sit on a path no view has a slot
//! for, which makes the audit entry unreachable rather than wrong.
//!
//! ## What a row means, and what it does not
//!
//! A row says the round trip does not preserve the path's *presence*: hand a
//! view a file carrying the label and its output has no label there. It says
//! nothing about why, and it is not a defect report. Several rows are
//! deliberate, `Repos_PosY` being read-only dead data nobody should model, and
//! several are genuine gaps waiting on the tracker. The reason belongs on the
//! type that owns the field, where the surrounding context is, rather than
//! duplicated into a table that would then have two places to drift.
//!
//! Presence rather than value, because value fidelity is a different question
//! with its own guard. A view that reads a field and writes it back wrong is a
//! round-trip defect; a view that has nowhere to put it at all is this.
//!
//! ## How it stays true
//!
//! `reader_absent_defaults` populates every label a schema declares, round
//! trips it, and compares what came back against this list. Both directions
//! fail: a path that stops surviving and is not listed, and a listed path that
//! starts surviving. The second is the one worth having, since closing a gap
//! and leaving the row behind would quietly shrink what the audit believes it
//! covers.
//!
//! Measured on a fully populated file rather than by dropping labels one at a
//! time. Dropping is what an earlier count did, and it reported every optional
//! container as a gap: strip `MiniGame.Player` and the reader yields no player,
//! so the writer emits none, which is the `Option` working rather than a field
//! the view lacks. That inflated the count to nearly double.
//!
//! A view with a dispatch flag is measured on every branch and a path counts
//! as carried if any branch carries it. `Git` reads a template-form area
//! without the blueprint fields, so judging it on one branch would report most
//! of its object lists as missing.

//! ## Not everything omitted is listed here
//!
//! Two labels are omitted by a conditional at their write site instead, and
//! this module is the wrong place to learn that. `Dlg`'s `DisplayInactive`
//! sits at a nested path [`OMITTED_AT_DEFAULT`](crate::coverage::OMITTED_AT_DEFAULT)
//! cannot key, and `Ute`'s
//! `Geometry` is omitted to avoid a load abort rather than because the value
//! is redundant. Each carries its reason and its test at the site, where the
//! context is; this is a pointer, so the count here is not mistaken for the
//! whole of what we leave out.

/// One schema path a view's round trip does not preserve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotCarried {
    /// The view type's name, as `stringify!` gives it.
    pub view: &'static str,
    /// Labels from the schema root down to the leaf.
    pub path: &'static [&'static str],
}

/// Every schema path no view branch carries, ordered by view then path.
pub const NOT_CARRIED: &[NotCarried] = &[
    NotCarried {
        view: "Dlg",
        path: &["EntryList", "Comment"],
    },
    NotCarried {
        view: "Dlg",
        path: &["EntryList", "RepliesList", "IsChild"],
    },
    NotCarried {
        view: "Dlg",
        path: &["EntryList", "RepliesList", "LinkComment"],
    },
    NotCarried {
        view: "Dlg",
        path: &["NumWords"],
    },
    NotCarried {
        view: "Dlg",
        path: &["ReplyList", "Comment"],
    },
    NotCarried {
        view: "Dlg",
        path: &["ReplyList", "EntriesList", "IsChild"],
    },
    NotCarried {
        view: "Dlg",
        path: &["ReplyList", "EntriesList", "LinkComment"],
    },
    NotCarried {
        view: "Dlg",
        path: &["StartingList", "IsChild"],
    },
    NotCarried {
        view: "Dlg",
        path: &["StartingList", "LinkComment"],
    },
    NotCarried {
        view: "Dlg",
        path: &["VO_ID"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaEffectList", "Length"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaEffectList", "Radius"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaEffectList", "Width"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaMap"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaMap", "AreaMapData"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaMap", "AreaMapDataSize"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaMap", "AreaMapResX"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaMap", "AreaMapResY"],
    },
    NotCarried {
        view: "Git",
        path: &["AreaProperties", "EnvAudio"],
    },
    NotCarried {
        view: "Git",
        path: &["Creature List", "Equip_ItemList", "TemplateResRef"],
    },
    NotCarried {
        view: "Git",
        path: &["Creature List", "ItemList", "TemplateResRef"],
    },
    NotCarried {
        view: "Git",
        path: &["Door List", "PortraitId"],
    },
    NotCarried {
        view: "Git",
        path: &["Placeable List", "PortraitId"],
    },
    NotCarried {
        view: "Git",
        path: &["StoreList", "ItemList", "TemplateResRef"],
    },
    NotCarried {
        view: "Git",
        path: &["TriggerList", "PortraitId"],
    },
    NotCarried {
        view: "Git",
        path: &["VarTable"],
    },
    NotCarried {
        view: "Git",
        path: &["WaypointList", "Appearance"],
    },
    NotCarried {
        view: "Git",
        path: &["WaypointList", "Description"],
    },
    NotCarried {
        view: "Git",
        path: &["WaypointList", "LinkedTo"],
    },
    NotCarried {
        view: "Git",
        path: &["WaypointList", "TemplateResRef"],
    },
    NotCarried {
        view: "Ifo",
        path: &["Creature List"],
    },
    NotCarried {
        view: "Ifo",
        path: &["SWVarTable"],
    },
    NotCarried {
        view: "Ifo",
        path: &["VarTable"],
    },
    NotCarried {
        view: "Utc",
        path: &["AmbientAnimState"],
    },
    NotCarried {
        view: "Utc",
        path: &["Animation"],
    },
    NotCarried {
        view: "Utc",
        path: &["AreaId"],
    },
    NotCarried {
        view: "Utc",
        path: &["ClassList", "SpellsPerDayList"],
    },
    NotCarried {
        view: "Utc",
        path: &["CreatnScrptFird"],
    },
    NotCarried {
        view: "Utc",
        path: &["CreatureSize"],
    },
    NotCarried {
        view: "Utc",
        path: &["DeadSelectable"],
    },
    NotCarried {
        view: "Utc",
        path: &["DetectMode"],
    },
    NotCarried {
        view: "Utc",
        path: &["Equip_ItemList", "ObjectId"],
    },
    NotCarried {
        view: "Utc",
        path: &["IsDestroyable"],
    },
    NotCarried {
        view: "Utc",
        path: &["IsRaiseable"],
    },
    NotCarried {
        view: "Utc",
        path: &["ItemList", "Infinite"],
    },
    NotCarried {
        view: "Utc",
        path: &["ItemList", "ObjectId"],
    },
    NotCarried {
        view: "Utc",
        path: &["ItemList", "Repos_PosY"],
    },
    NotCarried {
        view: "Utc",
        path: &["Listening"],
    },
    NotCarried {
        view: "Utc",
        path: &["LvlStatList"],
    },
    NotCarried {
        view: "Utc",
        path: &["PM_Appearance"],
    },
    NotCarried {
        view: "Utc",
        path: &["PM_IsDisguised"],
    },
    NotCarried {
        view: "Utc",
        path: &["StealthMode"],
    },
    NotCarried {
        view: "Uti",
        path: &["ModelPart1"],
    },
    NotCarried {
        view: "Utm",
        path: &["ItemList", "ObjectId"],
    },
    NotCarried {
        view: "Utm",
        path: &["ItemList", "Repos_PosY"],
    },
    NotCarried {
        view: "Utp",
        path: &["ItemList", "Infinite"],
    },
    NotCarried {
        view: "Utp",
        path: &["ItemList", "ObjectId"],
    },
    NotCarried {
        view: "Utp",
        path: &["ItemList", "Repos_PosY"],
    },
    NotCarried {
        view: "Utp",
        path: &["LoadScreenID"],
    },
    NotCarried {
        view: "Utp",
        path: &["OnFailToOpen"],
    },
    NotCarried {
        view: "Uts",
        path: &["XPosition"],
    },
    NotCarried {
        view: "Uts",
        path: &["YPosition"],
    },
    NotCarried {
        view: "Uts",
        path: &["ZPosition"],
    },
    NotCarried {
        view: "Utt",
        path: &["CreatorId"],
    },
    NotCarried {
        view: "Utt",
        path: &["XOrientation"],
    },
    NotCarried {
        view: "Utt",
        path: &["XPosition"],
    },
    NotCarried {
        view: "Utt",
        path: &["YOrientation"],
    },
    NotCarried {
        view: "Utt",
        path: &["YPosition"],
    },
    NotCarried {
        view: "Utt",
        path: &["ZOrientation"],
    },
    NotCarried {
        view: "Utt",
        path: &["ZPosition"],
    },
];

/// Whether a view's round trip preserves the path.
///
/// `true` for any path not listed, including paths that are not in the view's
/// schema at all, since the question this answers is "will this survive" and
/// an unknown path has nothing to lose.
#[must_use]
pub fn carries(view: &str, path: &[&str]) -> bool {
    !NOT_CARRIED
        .iter()
        .any(|row| row.view == view && row.path == path)
}

/// What makes a label's held value the same as its absence.
///
/// The list started as "the value equals the schema's audited constant",
/// which is the only form a scalar with a literal default can take. Two more
/// forms turned up among the labels that qualify, and both are the same
/// decision reached by a different equality test rather than a looser rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OmitWhen {
    /// The held value equals the schema's audited absent-value.
    AuditedConstant,
    /// The container holds nothing, which is what its absence leaves behind.
    ///
    /// A container has no [`DefaultValue`](rakata_formats::gff_schema::DefaultValue)
    /// by construction, so these can never be `AuditedConstant` however
    /// settled their behaviour is.
    Empty,
    /// The held value equals the sibling label its absent-value chains off.
    ///
    /// The payload names that sibling so the row states which chain it rests
    /// on, and so a test can check the label exists rather than trusting the
    /// call site to have picked the right one.
    Matches(&'static str),
}

/// One label a view stops emitting when it holds the engine's own default.
///
/// `files` is the number of files the label was looked for in when the row
/// was measured, across the install and the save corpus together. It appeared
/// in none of them, which is the whole justification for the row: a label no
/// real file carries is one we can stop writing without diverging from
/// anything. Recording the denominator rather than the conclusion is what
/// makes a row re-checkable, and what makes a row that later becomes wrong
/// identifiable rather than one of forty-six.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OmittedAtDefault {
    /// The view type's name, as `stringify!` gives it.
    pub view: &'static str,
    /// A root-level label. Nested paths are deliberately absent; see below.
    pub label: &'static str,
    /// Files examined when this row was measured. The label was in none.
    pub files: usize,
    /// The equality test that decides whether to omit.
    pub when: OmitWhen,
}

/// Every label a view omits rather than writing at its engine default.
///
/// # Why a list rather than a rule
///
/// The rule this could have been is "omit whenever the held value equals the
/// audited constant", and applied at each site it looks identical for these
/// forty-six. It is not the same rule. It would also drop a label out of a
/// file that carried it explicitly at its default value, which is a real
/// change to somebody's data justified by a constant we believe. This audit
/// corrected roughly seventy-five constants that were wrong in shipping code,
/// so "a constant we believe" is not a small caveat.
///
/// Listing the labels keeps the safety in the one place it can be checked. A
/// label absent from this list is written unconditionally, so forgetting to
/// add a row costs a redundant field rather than somebody's value.
///
/// # Root-level only
///
/// Two further labels qualify and are not here, because their write sites
/// serve more than one path: `Dlg`'s single `Speaker` write covers entry and
/// reply nodes and only the reply form is unwritten by vanilla, and the
/// item-entry writer is triplicated across placeables, stores and creatures
/// with a different answer on each. Both need the write side parameterized by
/// consumer first, which is tracked with the shared trap blocks.
///
/// # What checks it
///
/// Offline, a unit test holds every row to naming a live schema entry with an
/// audited constant, since a dead or unaudited entry has nothing to omit
/// against. That cannot check the corpus claim, so `validate gff --saves`
/// fails when a row names a label the corpus does carry. The two halves cover
/// what each can reach, which is the same split
/// [`NOT_CARRIED`] runs on.
pub const OMITTED_AT_DEFAULT: &[OmittedAtDefault] = &[
    OmittedAtDefault {
        view: "Are",
        label: "ChanceFog",
        files: 1057,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Are",
        label: "RestrictMode",
        files: 1057,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Are",
        label: "StealthXPCurrent",
        files: 1057,
        when: OmitWhen::Matches("StealthXPMax"),
    },
    OmittedAtDefault {
        view: "Are",
        label: "TransPendCurrID",
        files: 1057,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Are",
        label: "TransPendNextID",
        files: 1057,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Are",
        label: "TransPending",
        files: 1057,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ifo",
        label: "Mod_OnEquipItem",
        files: 1057,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utc",
        label: "Invulnerable",
        files: 2361,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utd",
        label: "Bearing",
        files: 575,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utd",
        label: "Invulnerable",
        files: 575,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utd",
        label: "OnDialog",
        files: 575,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utd",
        label: "OpenState",
        files: 575,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utd",
        label: "SecretDoorDC",
        files: 575,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "AreaList",
        files: 133,
        when: OmitWhen::Empty,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "AreaListMaxSize",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "CurrentSpawns",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "Exhausted",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "HeartbeatDay",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "HeartbeatTime",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "LastEntered",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "LastLeft",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "LastSpawnDay",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "LastSpawnTime",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "NumberSpawned",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "SpawnList",
        files: 133,
        when: OmitWhen::Empty,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "SpawnPointList",
        files: 133,
        when: OmitWhen::Empty,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "SpawnPoolActive",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "Started",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "XPosition",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "YPosition",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Ute",
        label: "ZPosition",
        files: 133,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uti",
        label: "DELETING",
        files: 993,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uti",
        label: "Dropable",
        files: 993,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uti",
        label: "MaxCharges",
        files: 993,
        when: OmitWhen::Matches("Charges"),
    },
    OmittedAtDefault {
        view: "Uti",
        label: "NewItem",
        files: 993,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uti",
        label: "NonEquippable",
        files: 993,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uti",
        label: "Pickpocketable",
        files: 993,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uti",
        label: "Upgrades",
        files: 993,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utp",
        label: "Animation",
        files: 1784,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utp",
        label: "DieWhenEmpty",
        files: 1784,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utp",
        label: "Invulnerable",
        files: 1784,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utp",
        label: "IsBodyBag",
        files: 1784,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utp",
        label: "IsCorpse",
        files: 1784,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utp",
        label: "OnDialog",
        files: 1784,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utp",
        label: "Open",
        files: 1784,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uts",
        label: "FixedVariance",
        files: 635,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Uts",
        label: "GeneratedType",
        files: 635,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utt",
        label: "Geometry",
        files: 1121,
        when: OmitWhen::Empty,
    },
    OmittedAtDefault {
        view: "Utt",
        label: "SetByPlayerParty",
        files: 1121,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utw",
        label: "XPosition",
        files: 2058,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utw",
        label: "YPosition",
        files: 2058,
        when: OmitWhen::AuditedConstant,
    },
    OmittedAtDefault {
        view: "Utw",
        label: "ZPosition",
        files: 2058,
        when: OmitWhen::AuditedConstant,
    },
];

/// Whether a view omits this root-level label when it equals its default.
#[must_use]
pub fn omits_at_default(view: &str, label: &str) -> bool {
    omit_rule(view, label).is_some()
}

/// The equality test a view omits this root-level label under, if any.
///
/// `None` for every label not listed, which is what makes forgetting a row
/// cost a redundant field rather than somebody's value.
#[must_use]
pub fn omit_rule(view: &str, label: &str) -> Option<OmitWhen> {
    OMITTED_AT_DEFAULT
        .iter()
        .find(|row| row.view == view && row.label == label)
        .map(|row| row.when)
}

#[cfg(test)]
mod tests {
    use super::{carries, omits_at_default, OmitWhen, NOT_CARRIED, OMITTED_AT_DEFAULT};

    #[test]
    fn a_listed_path_does_not_survive_and_its_neighbours_do() {
        assert!(!carries("Utp", &["ItemList", "ObjectId"]));
        // The same leaf, carried under a different view and a deeper path.
        // Sharing a label is not sharing a gap, which is the whole reason rows
        // are paths and not labels.
        assert!(carries("Git", &["StoreList", "ItemList", "ObjectId"]));
        assert!(carries("Utp", &["ItemList", "Dropable"]));
    }

    #[test]
    fn every_omitted_label_can_satisfy_the_rule_it_claims() {
        // Each rule fails differently, so each is checked against what it
        // needs. A constant row with no constant would never fire and the row
        // would be inert; an empty row on a scalar has no emptiness to test;
        // a matching row naming a sibling that does not exist rests on a
        // chain nobody can find. All three read as "listed and working".
        use rakata_formats::gff_schema::{FieldLife, GffSchema, GffType};
        let schema_for = |view: &str| -> &'static [rakata_formats::gff_schema::FieldSchema] {
            match view {
                "Are" => crate::Are::schema(),
                "Dlg" => crate::Dlg::schema(),
                "Ifo" => crate::Ifo::schema(),
                "Utc" => crate::Utc::schema(),
                "Utd" => crate::Utd::schema(),
                "Ute" => crate::Ute::schema(),
                "Uti" => crate::Uti::schema(),
                "Utp" => crate::Utp::schema(),
                "Uts" => crate::Uts::schema(),
                "Utt" => crate::Utt::schema(),
                "Utw" => crate::Utw::schema(),
                other => panic!("no schema wired for {other}"),
            }
        };
        let mut wrong = Vec::new();
        for row in OMITTED_AT_DEFAULT {
            let schema = schema_for(row.view);
            let Some(entry) = schema.iter().find(|field| field.label == row.label) else {
                wrong.push(format!(
                    "  {}.{}: no root-level schema entry",
                    row.view, row.label
                ));
                continue;
            };
            // Dead is the disqualifier here; `Unexamined` is not. An entry
            // nobody has checked makes no claim either way, so treating it as
            // dead would reject rows on the strength of an absent annotation.
            if matches!(
                entry.life,
                FieldLife::ReadOnlyDead(_) | FieldLife::WriteOnlyDead(_)
            ) {
                wrong.push(format!("  {}.{}: dead", row.view, row.label));
                continue;
            }
            match row.when {
                OmitWhen::AuditedConstant if entry.absent.value().is_none() => {
                    wrong.push(format!("  {}.{}: no audited constant", row.view, row.label));
                }
                OmitWhen::Empty if entry.expected_type != GffType::List => {
                    wrong.push(format!("  {}.{}: not a list", row.view, row.label));
                }
                OmitWhen::Matches(sibling)
                    if !schema.iter().any(|field| field.label == sibling) =>
                {
                    wrong.push(format!(
                        "  {}.{}: chains off {sibling}, which the schema does not declare",
                        row.view, row.label
                    ));
                }
                _ => {}
            }
            assert!(
                row.files > 0,
                "{}.{}: measured against no files",
                row.view,
                row.label
            );
        }
        assert!(
            wrong.is_empty(),
            "rows that cannot omit anything:\n{}",
            wrong.join("\n")
        );
    }

    #[test]
    fn an_unlisted_label_is_never_omitted() {
        // The fail-safe direction. Everything not named is written, so the
        // cost of forgetting a row is a redundant field.
        assert!(omits_at_default("Ute", "Started"));
        assert!(!omits_at_default("Ute", "Tag"));
        assert!(!omits_at_default("Utc", "Started"));
    }

    #[test]
    fn rows_are_sorted_and_unique() {
        // Sorted so a diff to this table reads as one insertion rather than a
        // reshuffle, and unique so a duplicate cannot make a count look right.
        let keys: Vec<_> = NOT_CARRIED.iter().map(|r| (r.view, r.path)).collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(keys, sorted);
    }
}
