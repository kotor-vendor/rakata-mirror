//! DLG (`.dlg`) schema-only stub.
//!
//! DLG resources are GFF-backed dialogue trees. A full typed model is deferred;
//! this module provides the engine-derived [`GffSchema`] for validation.

use rakata_formats::gff_schema::{FieldSchema, GffSchema, GffType};

/// Stub DLG type -- schema only, full typed model deferred.
pub struct Dlg {
    _private: (),
}

// =========================================================================
// Leaf sub-schemas (no nested children)
// =========================================================================

/// Entry->Reply link children (`RepliesList` entries within each EntryList node).
static ENTRY_REPLY_LINK_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Active",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Index",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "DisplayInactive",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
];

/// Reply->Entry link children (`EntriesList` entries within each ReplyList node).
///
/// Also used by `StartingList` entries (same schema: Active + Index).
static REPLY_ENTRY_LINK_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Active",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Index",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
];

/// AnimList entry children (per-node animation list).
static ANIM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Participant",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Animation",
        expected_type: GffType::UInt16,
        required: false,
        children: None,
    },
];

/// StuntList entry children (cutscene actor models).
static STUNT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Participant",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "StuntModel",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
];

// =========================================================================
// Node sub-schemas (reference leaf schemas)
// =========================================================================

/// Entry node children: LoadDialogBase + LoadDialogCamera + RepliesList link.
///
/// Entry nodes are NPC dialog lines. Each entry has a `RepliesList` linking
/// to reply nodes the player can choose from.
static ENTRY_NODE_CHILDREN: &[FieldSchema] = &[
    // --- LoadDialogBase fields ---
    FieldSchema {
        label: "Text",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Script",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Speaker",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "WaitFlags",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Quest",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "QuestEntry",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PlotIndex",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PlotXPPercentage",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Delay",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FadeType",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    // FadeColor is a Vector (ReadFieldVector) -- stored as Struct in GFF.
    FieldSchema {
        label: "FadeColor",
        expected_type: GffType::Struct,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FadeDelay",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FadeLength",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Sound",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "VO_ResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "SoundExists",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AnimList",
        expected_type: GffType::List,
        required: false,
        children: Some(ANIM_LIST_CHILDREN),
    },
    // --- LoadDialogCamera fields ---
    FieldSchema {
        label: "Listener",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CameraAngle",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CamHeightOffset",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TarHeightOffset",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CameraAnimation",
        expected_type: GffType::UInt16,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CamVidEffect",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CamFieldOfView",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    // --- Entry-specific link list ---
    FieldSchema {
        label: "RepliesList",
        expected_type: GffType::List,
        required: false,
        children: Some(ENTRY_REPLY_LINK_CHILDREN),
    },
];

/// Reply node children: LoadDialogBase + LoadDialogCamera + EntriesList link.
///
/// Reply nodes are PC dialog choices. Each reply has an `EntriesList` linking
/// to the next NPC entry nodes.
static REPLY_NODE_CHILDREN: &[FieldSchema] = &[
    // --- LoadDialogBase fields (identical to entry) ---
    FieldSchema {
        label: "Text",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Script",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Speaker",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "WaitFlags",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Quest",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "QuestEntry",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PlotIndex",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PlotXPPercentage",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Delay",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FadeType",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FadeColor",
        expected_type: GffType::Struct,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FadeDelay",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FadeLength",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Sound",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "VO_ResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "SoundExists",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AnimList",
        expected_type: GffType::List,
        required: false,
        children: Some(ANIM_LIST_CHILDREN),
    },
    // --- LoadDialogCamera fields (identical to entry) ---
    FieldSchema {
        label: "Listener",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CameraAngle",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CamHeightOffset",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TarHeightOffset",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CameraAnimation",
        expected_type: GffType::UInt16,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CamVidEffect",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CamFieldOfView",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    // --- Reply-specific link list ---
    FieldSchema {
        label: "EntriesList",
        expected_type: GffType::List,
        required: false,
        children: Some(REPLY_ENTRY_LINK_CHILDREN),
    },
];

impl GffSchema for Dlg {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Conversation config (13 scalars) ---
            FieldSchema {
                label: "CameraModel",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "DelayEntry",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "DelayReply",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "EndConversation",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "EndConverAbort",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Skippable",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "ConversationType",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "ComputerType",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "AmbientTrack",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "UnequipItems",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "UnequipHItem",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "AnimatedCut",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "OldHitCheck",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            // --- Lists (4) ---
            FieldSchema {
                label: "EntryList",
                expected_type: GffType::List,
                required: false,
                children: Some(ENTRY_NODE_CHILDREN),
            },
            FieldSchema {
                label: "ReplyList",
                expected_type: GffType::List,
                required: false,
                children: Some(REPLY_NODE_CHILDREN),
            },
            FieldSchema {
                label: "StartingList",
                expected_type: GffType::List,
                required: false,
                children: Some(REPLY_ENTRY_LINK_CHILDREN),
            },
            FieldSchema {
                label: "StuntList",
                expected_type: GffType::List,
                required: false,
                children: Some(STUNT_LIST_CHILDREN),
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_field_count() {
        // 13 scalars + 4 lists = 17
        assert_eq!(Dlg::schema().len(), 17);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Dlg::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in DLG schema");
    }

    #[test]
    fn schema_entry_node_count() {
        let entry_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "EntryList")
            .expect("EntryList must exist");
        let children = entry_list.children.expect("EntryList must have children");
        assert_eq!(children.len(), 26);
    }

    #[test]
    fn schema_reply_node_count() {
        let reply_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "ReplyList")
            .expect("ReplyList must exist");
        let children = reply_list.children.expect("ReplyList must have children");
        assert_eq!(children.len(), 26);
    }

    #[test]
    fn schema_starting_list_uses_reply_entry_link() {
        let starting_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "StartingList")
            .expect("StartingList must exist");
        let children = starting_list
            .children
            .expect("StartingList must have children");
        assert_eq!(children.len(), 2);
    }

    #[test]
    fn schema_entry_node_no_duplicate_labels() {
        let entry_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "EntryList")
            .unwrap();
        let children = entry_list.children.unwrap();
        let mut labels: Vec<&str> = children.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in ENTRY_NODE");
    }

    #[test]
    fn schema_reply_node_no_duplicate_labels() {
        let reply_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "ReplyList")
            .unwrap();
        let children = reply_list.children.unwrap();
        let mut labels: Vec<&str> = children.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in REPLY_NODE");
    }

    #[test]
    fn schema_stunt_list_has_children() {
        let stunt_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "StuntList")
            .expect("StuntList must exist");
        let children = stunt_list.children.expect("StuntList must have children");
        assert_eq!(children.len(), 2);
    }

    #[test]
    fn schema_entry_replies_list_has_children() {
        let entry_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "EntryList")
            .unwrap();
        let entry_children = entry_list.children.unwrap();
        let replies_list = entry_children
            .iter()
            .find(|f| f.label == "RepliesList")
            .expect("RepliesList must exist in entry node");
        let link_children = replies_list
            .children
            .expect("RepliesList must have children");
        assert_eq!(link_children.len(), 3);
    }

    #[test]
    fn schema_reply_entries_list_has_children() {
        let reply_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "ReplyList")
            .unwrap();
        let reply_children = reply_list.children.unwrap();
        let entries_list = reply_children
            .iter()
            .find(|f| f.label == "EntriesList")
            .expect("EntriesList must exist in reply node");
        let link_children = entries_list
            .children
            .expect("EntriesList must have children");
        assert_eq!(link_children.len(), 2);
    }

    #[test]
    fn schema_entry_anim_list_has_children() {
        let entry_list = Dlg::schema()
            .iter()
            .find(|f| f.label == "EntryList")
            .unwrap();
        let entry_children = entry_list.children.unwrap();
        let anim_list = entry_children
            .iter()
            .find(|f| f.label == "AnimList")
            .expect("AnimList must exist in entry node");
        let anim_children = anim_list.children.expect("AnimList must have children");
        assert_eq!(anim_children.len(), 2);
    }
}
