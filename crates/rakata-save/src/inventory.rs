//! `INVENTORY`: the party's shared item stash.
//!
//! The `INV ` tag appears nowhere else and the one `ItemList` is the whole
//! schema, so this view is a wrapper over a type that already exists rather
//! than new modelling. Its elements are the same `SaveCreature`-serialized
//! item snapshots a saved creature carries, which is why the elements are
//! [`SavedItem`](rakata_generics::SavedItem) and the placement block beside it.
//!
//! The stash is stored under the generic resource type `0` rather than a
//! dedicated one, so it is found by name. The magic is what identifies it.

use rakata_formats::{GffModel, GffStruct};
use rakata_generics::git::GitObjectPlacement;
use rakata_generics::SavedItem;

/// The party's shared item stash, as `INVENTORY` stores it.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct Inv {
    /// Every item in the stash (`ItemList`).
    ///
    /// Unbounded on both sides: the engine's writer walks its own item array
    /// on a full-width index and its reader walks the GFF list count, with no
    /// ceiling compared against in either loop. A save holding exactly 255 is
    /// that player's stash rather than the engine stopping there.
    #[gff(
        ItemList,
        live,
        unexamined,
        list = SavedItem,
        element_extra = GitObjectPlacement,
        element_id = 0
    )]
    pub items: Vec<SavedItem>,
}

impl Inv {
    /// Projects an `INVENTORY` root struct.
    ///
    /// Infallible: the one label is optional and an absent list is an empty
    /// stash, so there is nothing for a caller to handle. Whether the engine
    /// agrees about the absent case is unexamined, and no save measured omits
    /// the label.
    pub fn from_root(root: &GffStruct) -> Self {
        Self::read_declared(root)
    }

    /// Builds an `INVENTORY` root struct.
    pub fn to_gff(&self) -> GffStruct {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);
        root
    }
}

#[cfg(test)]
mod tests {
    use rakata_formats::schema::HasSchema;
    use rakata_formats::{read_erf_from_bytes, read_gff_from_bytes, GffValue};

    use super::*;

    /// Every committed save, because the stash is the one flat resource whose
    /// size varies by orders of magnitude across them.
    const SLOTS: [&str; 4] = [
        "000000 - QUICKSAVE",
        "000001 - AUTOSAVE",
        "000007 - Game6",
        "000008 - Game7",
    ];

    /// The `INVENTORY` bytes out of a committed save's archive.
    ///
    /// By name, not by type: the stash is stored under the generic resource
    /// type `0`, so a type lookup would find it alongside anything else the
    /// working-directory sweep left untyped.
    fn stash_bytes(slot: &str) -> Vec<u8> {
        let path = format!(
            "{}/../../fixtures/saves/{slot}/SAVEGAME.sav",
            env!("CARGO_MANIFEST_DIR")
        );
        let erf =
            read_erf_from_bytes(&std::fs::read(path).expect("read")).expect("the save is an ERF");
        erf.resources
            .into_iter()
            .find(|res| res.resref.to_string().eq_ignore_ascii_case("inventory"))
            .expect("every save carries a stash")
            .data
    }

    #[test]
    fn every_committed_save_reads_a_non_empty_stash() {
        for slot in SLOTS {
            let bytes = stash_bytes(slot);
            let gff = read_gff_from_bytes(&bytes).expect("the stash is a GFF");
            assert_eq!(&gff.file_type, b"INV ", "{slot}");

            let stash = Inv::from_root(&gff.root);
            assert!(!stash.items.is_empty(), "{slot} read an empty stash");

            // Against the tree rather than a constant: the count is that
            // player's stash, and hard-coding four numbers would make the
            // fixtures unreplaceable.
            let Some(GffValue::List(elements)) = gff.root.field("ItemList") else {
                panic!("{slot} has no ItemList");
            };
            assert_eq!(stash.items.len(), elements.len(), "{slot}");
            assert!(
                stash.items.iter().any(|item| item.base_item != 0),
                "{slot} read every item as blank, so the elements are not \
                 being decoded"
            );
        }
    }

    /// The one label is the whole schema, per `docs/src/formats/save/index.md`.
    /// A save carrying more would mean the page is wrong rather than that this
    /// view is incomplete, so it is worth knowing which.
    #[test]
    fn the_stash_carries_one_label_and_the_view_declares_it() {
        let declared: Vec<&str> = Inv::schema()
            .iter()
            .map(|field| field.label.as_str())
            .collect();
        assert_eq!(declared, ["ItemList"]);

        for slot in SLOTS {
            let gff = read_gff_from_bytes(&stash_bytes(slot)).expect("parse");
            let carried: Vec<String> = gff
                .root
                .fields
                .iter()
                .map(|field| field.label.to_string())
                .collect();
            assert_eq!(carried, ["ItemList"], "{slot}");
        }
    }

    /// Elements are all struct id `0`, which is what the declaration says.
    /// A creature's own `ItemList` declares `positional` for the same element
    /// type, and neither schema guard reaches a saved form to compare them.
    #[test]
    fn every_stash_element_carries_struct_id_zero() {
        for slot in SLOTS {
            let gff = read_gff_from_bytes(&stash_bytes(slot)).expect("parse");
            let Some(GffValue::List(elements)) = gff.root.field("ItemList") else {
                panic!("{slot} has no ItemList");
            };
            assert!(
                elements.iter().all(|element| element.struct_id == 0),
                "{slot} carries an element with a non-zero id"
            );
        }
    }

    #[test]
    fn a_stash_round_trips_through_the_view() {
        for slot in SLOTS {
            let gff = read_gff_from_bytes(&stash_bytes(slot)).expect("parse");
            let stash = Inv::from_root(&gff.root);
            assert_eq!(Inv::from_root(&stash.to_gff()), stash, "{slot}");
        }
    }
}
