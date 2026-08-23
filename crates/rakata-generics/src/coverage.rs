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
//! sits at a nested path, and the omit opt-in on a schema entry is root-level
//! only; `Ute`'s `Geometry` is omitted to avoid a load abort rather than
//! because the value is redundant. Each carries its reason and its test at
//! the site, where the context is; this is a pointer, so nothing here is
//! mistaken for the whole of what we leave out.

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

#[cfg(test)]
mod tests {
    use super::{carries, NOT_CARRIED};

    #[test]
    fn a_listed_path_does_not_survive_and_its_neighbours_do() {
        assert!(!carries("Utp", &["ItemList", "ObjectId"]));
        // The same leaf, carried under a different view and a deeper path.
        // Sharing a label is not sharing a gap, which is the whole reason rows
        // are paths and not labels.
        assert!(carries("Git", &["StoreList", "ItemList", "ObjectId"]));
        assert!(carries("Utp", &["ItemList", "Dropable"]));
    }

    // Two tests are gone with their subject, both for the same reason.
    // Every view has moved to `rakata_formats::schema::Field`, so no schema
    // this module can walk declares an omission at all: the opt-in checker
    // had nothing to check and the positive-and-negative pair had `Are`'s
    // last `omit_at_default` under it. Leaving either in place would be a
    // green result asserting nothing.
    //
    // What replaced them is stricter than a test. An omission whose test is
    // equality with the engine's absent-value does not compile on a field
    // that has none, and the derive's probe asserts the row carries the
    // population it was measured against.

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
