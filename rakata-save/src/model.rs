//! Typed K1 save-domain model used by backend read/write flows.

/// Top-level editable save model.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveEditorModel {
    /// Save metadata from `savenfo`.
    pub nfo: SaveNfoModel,
    /// Global variable values from `globalvars`.
    pub globals: GlobalsModel,
    /// Party-table state from `partytable`.
    pub party: PartyTableModel,
    /// Character data extracted from module leader + `pc`/`availnpc*` resources.
    pub characters: Vec<CharacterModel>,
    /// Inventory entries from `inventory`.
    pub inventory: Vec<InventoryItemModel>,
    /// Door states from module GIT, when available.
    pub doors: Vec<DoorModel>,
}

/// Global variable groups.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlobalsModel {
    /// Numeric globals.
    pub numbers: Vec<NumberGlobalModel>,
    /// Boolean globals.
    pub booleans: Vec<BooleanGlobalModel>,
}

/// Numeric global variable entry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NumberGlobalModel {
    /// Global symbol name.
    pub name: String,
    /// Numeric value.
    pub value: u8,
}

/// Boolean global variable entry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BooleanGlobalModel {
    /// Global symbol name.
    pub name: String,
    /// Boolean value.
    pub value: bool,
}

/// Save metadata fields (`savenfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct SaveNfoModel {
    /// Save display name.
    pub save_name: String,
    /// Player name. K1 saves can omit this field.
    pub pc_name: Option<String>,
    /// Area label shown by the game.
    pub area_name: String,
    /// Last-module resref.
    pub last_module: String,
    /// Global cheat-used flag.
    pub cheat_used: bool,
    /// Playtime counter.
    pub time_played: u32,
}

/// Party-table data (`partytable`).
#[derive(Debug, Clone, PartialEq)]
pub struct PartyTableModel {
    /// Party credits.
    pub credits: u32,
    /// Shared XP pool.
    pub party_xp: i32,
    /// Party-table cheat-used flag.
    pub cheat_used: bool,
    /// Party member list.
    pub members: Vec<PartyMemberModel>,
    /// Available/selectable NPC flags.
    pub available_npcs: Vec<AvailableNpcModel>,
    /// Journal entries.
    pub journal_entries: Vec<JournalEntryModel>,
    // TODO(scope): TSL-only `PT_ITEM_COMPONEN`, `PT_ITEM_CHEMICAL`, and `PT_INFLUENCE`
    // are intentionally not modeled in K1 backend APIs.
}

/// Party member row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartyMemberModel {
    /// Member ID.
    pub member_id: i32,
    /// Leader marker.
    pub is_leader: bool,
}

/// Available NPC row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvailableNpcModel {
    /// Availability flag.
    pub npc_available: bool,
    /// Selectability flag.
    pub npc_selectable: bool,
}

/// Journal entry row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JournalEntryModel {
    /// Plot ID.
    pub plot_id: String,
    /// Journal state/stage.
    pub state: i32,
    /// Date field.
    pub date: u32,
    /// Time field.
    pub time: u32,
}

/// Character summary row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CharacterModel {
    /// Source resref label.
    pub source: String,
    /// Selected player-list index for `leader:*` sources.
    ///
    /// For non-leader resources (`pc`, `availnpc*`), this is `None`.
    pub leader_list_index: Option<usize>,
    /// Character tag.
    pub tag: String,
    /// Localized/plain first name projection.
    pub first_name: String,
}

/// Inventory item row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InventoryItemModel {
    /// Stable source index in item list.
    pub index: usize,
    /// Tag.
    pub tag: String,
    /// Stack size.
    pub stack_size: u16,
    /// Current charges.
    pub charges: u8,
    /// Max charges.
    pub max_charges: u8,
    /// New-item flag.
    pub is_new_item: bool,
    /// K1 upgrades bitfield.
    pub upgrades: u32,
    // TODO(scope): TSL-only `UpgradeSlot0..` fields are intentionally not modeled in K1 backend APIs.
}

/// Door state row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DoorModel {
    /// Owning module resref.
    pub module_resref: String,
    /// Stable source index in door list.
    pub index: usize,
    /// Tag.
    pub tag: String,
    /// Locked flag.
    pub locked: bool,
    /// Open-state byte.
    pub open_state: u8,
}
