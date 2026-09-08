//! The words this editor uses for fields, in one place.
//!
//! # Why this is not in the schema
//!
//! `Credits` is a word this editor chose. `PT_GOLD` is a fact about the format.
//! A CLI or a localized build would choose differently and neither would be
//! wrong, so the display name lives here and the schema keeps only the engine
//! spelling.
//!
//! # Two consumers, opposite directions
//!
//! Change review has a path and wants the word: what do I call `PT_GOLD`. That
//! is [`Words::of`], and it is the direction with a caller today.
//!
//! Search will come from the other end, holding a word and wanting the paths,
//! so that somebody who read a decade-old thread saying "set `GoodEvil` to 100"
//! lands on the control whatever the panel labels it. The table is keyed on a
//! [`Spot`] rather than a path for that reason: a search result has to turn
//! back into an address, and a route plus its container is what does that. The
//! lookup itself lands with the feature that calls it rather than sitting here
//! uncalled.
//!
//! # A word is attached to a route, and the route is checked
//!
//! Each entry names a container and a route through that container's schema,
//! and building the table resolves every one of them. A word attached to a
//! route no schema declares is dead weight nobody would notice, which is what
//! the literals scattered through the panels were at risk of becoming every
//! time a view changed. [`Words::build`] reports one at startup and a test
//! fails on any.

use std::collections::BTreeMap;

use rakata_formats::schema::{routes_under, Field, FieldRoute};
use rakata_formats::GffDocument;

/// One field this editor has its own word for.
struct Wording {
    /// The container whose schema declares the route.
    magic: [u8; 4],
    /// Where the field sits, as the route renders.
    route: &'static str,
    /// What this editor calls it.
    word: &'static str,
}

/// Every field this editor names, and what it calls each one.
///
/// Deliberately short. A word earns its place by being one somebody would
/// search for or would fail to recognise from the engine spelling; a label
/// that already reads as English gets left alone rather than restated.
const WORDINGS: &[Wording] = &[
    Wording {
        magic: *b"NFO ",
        route: "SAVEGAMENAME",
        word: "Save name",
    },
    Wording {
        magic: *b"NFO ",
        route: "AREANAME",
        word: "Area",
    },
    Wording {
        magic: *b"NFO ",
        route: "LASTMODULE",
        word: "Last module",
    },
    Wording {
        magic: *b"NFO ",
        route: "TIMEPLAYED",
        word: "Playtime",
    },
    Wording {
        magic: *b"NFO ",
        route: "CHEATUSED",
        word: "Cheat used",
    },
    Wording {
        magic: *b"PT  ",
        route: "PT_GOLD",
        word: "Credits",
    },
    Wording {
        magic: *b"PT  ",
        route: "PT_XP_POOL",
        word: "Party XP",
    },
    Wording {
        magic: *b"PT  ",
        route: "PT_CHEAT_USED",
        word: "Cheat used",
    },
    Wording {
        magic: *b"PT  ",
        route: "JNL_Entries[].JNL_PlotID",
        word: "Quest",
    },
    Wording {
        magic: *b"PT  ",
        route: "JNL_Entries[].JNL_State",
        word: "Stage",
    },
    Wording {
        magic: *b"PT  ",
        route: "PT_AVAIL_NPCS[].PT_NPC_AVAIL",
        word: "Recruited",
    },
    Wording {
        magic: *b"PT  ",
        route: "PT_AVAIL_NPCS[].PT_NPC_SELECT",
        word: "Selectable",
    },
    Wording {
        magic: *b"UTC ",
        route: "CurrentHitPoints",
        word: "Hit points",
    },
    Wording {
        magic: *b"UTC ",
        route: "MaxHitPoints",
        word: "Max hit points",
    },
    Wording {
        magic: *b"UTC ",
        route: "CurrentForce",
        word: "Force points",
    },
    // No `ArmorClass`. The `UTC ` schema does not declare the label at all,
    // because the engine recomputes it on load rather than reading it, and a
    // word here would name a field no panel shows. `MaxHitPoints` above is the
    // same kind of field and is declared, so it keeps its word and the party
    // sheet draws it read-only.
    Wording {
        magic: *b"UTC ",
        route: "Str",
        word: "Strength",
    },
    Wording {
        magic: *b"UTC ",
        route: "Dex",
        word: "Dexterity",
    },
    Wording {
        magic: *b"UTC ",
        route: "Con",
        word: "Constitution",
    },
    Wording {
        magic: *b"UTC ",
        route: "Int",
        word: "Intelligence",
    },
    Wording {
        magic: *b"UTC ",
        route: "Wis",
        word: "Wisdom",
    },
    Wording {
        magic: *b"UTC ",
        route: "Cha",
        word: "Charisma",
    },
    Wording {
        magic: *b"UTC ",
        route: "GoodEvil",
        word: "Light or dark side",
    },
    Wording {
        magic: *b"UTC ",
        route: "Experience",
        word: "Experience",
    },
];

/// Where one named field sits.
///
/// The container as well as the route, because a route is only unique inside
/// the schema that declares it and `Tag` is in most of them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Spot {
    /// The container this sits in.
    magic: [u8; 4],
    /// Where the field sits, for turning into an address once indices are
    /// known.
    route: FieldRoute,
}

/// Every field this editor has a word for.
///
/// Built once. `routes_under` allocates the whole route set per call, so
/// asking it per frame would enumerate every schema in the workspace to draw
/// one label.
#[derive(Debug)]
pub(crate) struct Words {
    said: BTreeMap<Spot, &'static str>,
}

impl Words {
    /// Resolves every declared word against the schema that should carry it.
    ///
    /// A declaration whose route no schema declares is reported and skipped.
    /// It is dead either way; saying so at startup is what stops it being dead
    /// and silent, which is what the panels' scattered literals were.
    pub(crate) fn build() -> Self {
        let mut said = BTreeMap::new();
        for wording in WORDINGS {
            match resolve(wording) {
                Some(spot) => {
                    said.insert(spot, wording.word);
                }
                None => tracing::error!(
                    route = wording.route,
                    word = wording.word,
                    "a word names a route no schema declares"
                ),
            }
        }
        Self { said }
    }

    /// What this editor calls the field `at` names, if it calls it anything.
    ///
    /// `None` for every field nobody chose a word for, which is nearly all of
    /// them. A caller shows the engine spelling then, because a field with no
    /// chosen word is not a field with no name.
    pub(super) fn of(&self, document: &GffDocument, at: &rakata_formats::GffPath) -> Option<&str> {
        self.named(document.gff().file_type, at)
    }

    /// The same, for a caller naming the container rather than holding one.
    ///
    /// A panel showing a value the mount already decoded has no document in
    /// hand and should not open one to fetch a label. It knows which file the
    /// value came out of, which is the only thing [`of`](Self::of) reads from
    /// the document anyway.
    pub(super) fn named(&self, magic: [u8; 4], at: &rakata_formats::GffPath) -> Option<&str> {
        let spot = Spot {
            magic,
            route: FieldRoute::from(at),
        };
        self.said.get(&spot).copied()
    }
}

/// The spot a declaration names, if its container declares that route.
fn resolve(wording: &Wording) -> Option<Spot> {
    let parts = parts_of_magic(wording.magic)?;
    // Compared on the rendered route rather than parsed, because a route's
    // text is what the declaration above is written in and `routes_under` is
    // the only thing that builds one from a schema.
    routes_under(parts)
        .into_iter()
        .find(|(route, _): &(FieldRoute, &'static Field)| route.to_string() == wording.route)
        .map(|(route, _)| Spot {
            magic: wording.magic,
            route,
        })
}

/// The schema parts for a container magic, from whichever crate owns it.
fn parts_of_magic(magic: [u8; 4]) -> Option<&'static [&'static [Field]]> {
    rakata_generics::schema_for(magic).or_else(|| rakata_save::schema_for(magic))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every word this editor declares is attached to a field some schema
    /// really carries.
    ///
    /// The whole reason the table resolves rather than storing text. A word on
    /// a route that no longer exists is dead and silent: the panel falls back
    /// to the engine spelling, search never offers it, and nothing says why.
    #[test]
    fn every_declared_word_lands_on_a_field_that_exists() {
        let orphans: Vec<&str> = WORDINGS
            .iter()
            .filter(|wording| resolve(wording).is_none())
            .map(|wording| wording.route)
            .collect();
        assert_eq!(
            orphans,
            Vec::<&str>::new(),
            "these routes are named here and declared by no schema"
        );
        assert_eq!(
            Words::build().said.len(),
            WORDINGS.len(),
            "two declarations resolved to the same spot"
        );
    }

    /// Every field a panel draws a label for has a word here.
    ///
    /// The panels read their labels from this table and fall back to the engine
    /// spelling, which is silent: a word removed from here would turn a row
    /// into `PT_XP_POOL` and nothing would fail. This is what fails instead.
    ///
    /// The routes are listed rather than derived, because a panel's rows are
    /// laid out one at a time and there is no array to walk. That makes this a
    /// second copy of the list, which is why it holds only the routes and not
    /// the words: it can go stale about which fields a panel shows, and it
    /// cannot go stale about what they are called.
    #[test]
    fn every_label_a_panel_draws_comes_from_here() {
        let words = Words::build();
        let drawn: &[([u8; 4], &str)] = &[
            // Overview: the facts it reads off the mount, then the fields it
            // edits in two different files.
            (*b"NFO ", "AREANAME"),
            (*b"NFO ", "LASTMODULE"),
            (*b"NFO ", "TIMEPLAYED"),
            (*b"NFO ", "SAVEGAMENAME"),
            (*b"NFO ", "CHEATUSED"),
            (*b"PT  ", "PT_GOLD"),
            (*b"PT  ", "PT_XP_POOL"),
            // Journal: its two column headings.
            (*b"PT  ", "JNL_Entries[0].JNL_PlotID"),
            (*b"PT  ", "JNL_Entries[0].JNL_State"),
        ];

        let missing: Vec<&str> = drawn
            .iter()
            .filter(|(magic, route)| {
                words
                    .named(*magic, &route.parse().expect("a literal address"))
                    .is_none()
            })
            .map(|(_, route)| *route)
            .collect();
        assert_eq!(
            missing,
            Vec::<&str>::new(),
            "these would draw their engine spelling as a label"
        );
    }

    /// A route inside a list resolves, so the table is not quietly limited to
    /// root fields.
    ///
    /// The journal and the roster are both list-shaped, and a table that held
    /// only root fields would look healthy: every entry resolves, nothing is
    /// reported, and the fields somebody most wants to find are absent.
    #[test]
    fn a_field_inside_a_list_has_a_word() {
        let words = Words::build();
        let nested = words
            .said
            .keys()
            .filter(|spot| spot.route.to_string().contains("[]"))
            .count();
        assert!(
            nested >= 4,
            "only {nested} words sit inside a list, so list routes may not resolve at all"
        );
    }
}
