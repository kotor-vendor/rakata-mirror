//! DLG (Dialogue) field schema — 13 root scalars + 4 lists, complex tree
//! structure with shared per-node fields.
//!
//! Source: `CSWSDialog::LoadDialog` (`0x005a2ae0`), `LoadDialogBase`
//! (`0x0059f5f0`), `LoadDialogLinkedNode` (`0x0059ec10`), `LoadDialogCamera`
//! (`0x0059eaa0`). See evidence_log.md.
//!
//! DLG is a conversation tree: `EntryList` (NPC lines) and `ReplyList` (PC
//! choices) share per-node fields from `LoadDialogBase` + `LoadDialogCamera`.
//! Entries link to replies via `RepliesList`; replies link back to entries via
//! `EntriesList`. `StartingList` provides dialog entry points.
//!
//! Key behavioral quirks:
//! - `Skippable` defaults to 1 (true) — not 0.
//! - `CameraID` forced to -1 when `CameraAngle` != 6 (placeable camera mode).
//! - `CamFieldOfView` forced to -1.0 when field missing or negative.
//! - `Sound`/`VO_ResRef` fallback chain: Sound → VO_ResRef → SoundExists=0.
//! - `Delay` 0xFFFFFFFF triggers special wait-for-sound behavior.
//! - `FadeType` 0 or failed read → all fade fields zeroed.

use crate::schema::{FieldSchema, GffType};

/// Root fields the K1 engine reads from DLG GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Conversation config ---
    FieldSchema {
        label: "CameraModel",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "DelayEntry",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "DelayReply",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "EndConversation",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "EndConverAbort",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Skippable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "ConversationType",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "ComputerType",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AmbientTrack",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "UnequipItems",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "UnequipHItem",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AnimatedCut",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "OldHitCheck",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Lists ---
    FieldSchema {
        label: "EntryList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "ReplyList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "StartingList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "StuntList",
        expected_type: GffType::List,
        required: false,
    },
];

// =========================================================================
// Per-node sub-schemas (shared by EntryList and ReplyList entries)
// =========================================================================

/// Entry node fields: LoadDialogBase + LoadDialogCamera + RepliesList link.
///
/// Entry nodes are NPC dialog lines. Each entry has a `RepliesList` linking
/// to reply nodes the player can choose from.
#[allow(dead_code)]
pub static ENTRY_NODE_SCHEMA: &[FieldSchema] = &[
    // --- LoadDialogBase fields ---
    FieldSchema {
        label: "Text",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Script",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Speaker",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "WaitFlags",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Quest",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "QuestEntry",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "PlotIndex",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "PlotXPPercentage",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Delay",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "FadeType",
        expected_type: GffType::UInt8,
        required: false,
    },
    // FadeColor is a Vector (ReadFieldVector) — stored as Struct in GFF.
    FieldSchema {
        label: "FadeColor",
        expected_type: GffType::Struct,
        required: false,
    },
    FieldSchema {
        label: "FadeDelay",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "FadeLength",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Sound",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "VO_ResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "SoundExists",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AnimList",
        expected_type: GffType::List,
        required: false,
    },
    // --- LoadDialogCamera fields ---
    FieldSchema {
        label: "Listener",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "CameraAngle",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "CamHeightOffset",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "TarHeightOffset",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "CameraAnimation",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "CamVidEffect",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "CamFieldOfView",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Entry-specific link list ---
    FieldSchema {
        label: "RepliesList",
        expected_type: GffType::List,
        required: false,
    },
];

/// Reply node fields: LoadDialogBase + LoadDialogCamera + EntriesList link.
///
/// Reply nodes are PC dialog choices. Each reply has an `EntriesList` linking
/// to the next NPC entry nodes.
#[allow(dead_code)]
pub static REPLY_NODE_SCHEMA: &[FieldSchema] = &[
    // --- LoadDialogBase fields (identical to entry) ---
    FieldSchema {
        label: "Text",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Script",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Speaker",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "WaitFlags",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Quest",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "QuestEntry",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "PlotIndex",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "PlotXPPercentage",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Delay",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "FadeType",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "FadeColor",
        expected_type: GffType::Struct,
        required: false,
    },
    FieldSchema {
        label: "FadeDelay",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "FadeLength",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Sound",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "VO_ResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "SoundExists",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AnimList",
        expected_type: GffType::List,
        required: false,
    },
    // --- LoadDialogCamera fields (identical to entry) ---
    FieldSchema {
        label: "Listener",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "CameraAngle",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "CamHeightOffset",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "TarHeightOffset",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "CameraAnimation",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "CamVidEffect",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "CamFieldOfView",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Reply-specific link list ---
    FieldSchema {
        label: "EntriesList",
        expected_type: GffType::List,
        required: false,
    },
];

// =========================================================================
// Link sub-schemas
// =========================================================================

/// Entry→Reply link fields (`RepliesList` entries within each EntryList node).
///
/// Includes `DisplayInactive` which controls whether inactive replies are
/// shown greyed-out to the player.
#[allow(dead_code)]
pub static ENTRY_REPLY_LINK_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Active",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Index",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "DisplayInactive",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Reply→Entry link fields (`EntriesList` entries within each ReplyList node).
///
/// Also used by `StartingList` entries (same schema: Active + Index).
#[allow(dead_code)]
pub static REPLY_ENTRY_LINK_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Active",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Index",
        expected_type: GffType::UInt32,
        required: false,
    },
];

// =========================================================================
// Animation and stunt sub-schemas
// =========================================================================

/// AnimList entry fields (per-node animation list).
#[allow(dead_code)]
pub static ANIM_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Participant",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Animation",
        expected_type: GffType::UInt16,
        required: false,
    },
];

/// StuntList entry fields (cutscene actor models).
#[allow(dead_code)]
pub static STUNT_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Participant",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "StuntModel",
        expected_type: GffType::ResRef,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_field_count() {
        // 13 scalars + 4 lists = 17
        assert_eq!(SCHEMA.len(), 17);
    }

    #[test]
    fn node_schema_field_counts() {
        // 17 base + 8 camera + 1 link list = 26
        assert_eq!(ENTRY_NODE_SCHEMA.len(), 26);
        assert_eq!(REPLY_NODE_SCHEMA.len(), 26);
    }

    #[test]
    fn link_schema_field_counts() {
        assert_eq!(ENTRY_REPLY_LINK_SCHEMA.len(), 3);
        assert_eq!(REPLY_ENTRY_LINK_SCHEMA.len(), 2);
    }

    #[test]
    fn sub_list_schema_field_counts() {
        assert_eq!(ANIM_LIST_SCHEMA.len(), 2);
        assert_eq!(STUNT_LIST_SCHEMA.len(), 2);
    }

    #[test]
    fn no_duplicate_labels() {
        let schemas: &[(&str, &[FieldSchema])] = &[
            ("ROOT", SCHEMA),
            ("ENTRY_NODE", ENTRY_NODE_SCHEMA),
            ("REPLY_NODE", REPLY_NODE_SCHEMA),
            ("ENTRY_REPLY_LINK", ENTRY_REPLY_LINK_SCHEMA),
            ("REPLY_ENTRY_LINK", REPLY_ENTRY_LINK_SCHEMA),
            ("ANIM_LIST", ANIM_LIST_SCHEMA),
            ("STUNT_LIST", STUNT_LIST_SCHEMA),
        ];
        for (name, schema) in schemas {
            let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
            labels.sort();
            let before = labels.len();
            labels.dedup();
            assert_eq!(before, labels.len(), "duplicate labels in DLG {name}");
        }
    }
}
