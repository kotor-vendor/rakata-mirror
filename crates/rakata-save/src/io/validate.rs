//! Save validation helpers.
//!
//! This module provides structured diagnostics for K1 save models so callers
//! can surface actionable pre-save feedback in UI flows.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rakata_core::ResourceType;
use rakata_formats::{read_gff_from_bytes, read_save_archive_from_bytes, Gff, GffStruct, GffValue};

use crate::model::{CharacterModel, SaveEditorModel};

use super::map_gff::{find_resource_index_opt, read_module_git_gff};
use super::{open_save, OpenedSave, SaveEditorError};

const K1_PARTY_AVAILABLE_NPC_COUNT: usize = 9;

/// Validation severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveValidationSeverity {
    /// Validation issue that should block save operations.
    Error,
    /// Validation issue that is survivable but potentially surprising.
    Warning,
}

/// Structured validation diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveValidationDiagnostic {
    /// Severity category.
    pub severity: SaveValidationSeverity,
    /// Stable machine-readable code.
    pub code: &'static str,
    /// Model/resource path to the issue source.
    pub path: String,
    /// Human-readable explanation.
    pub message: String,
}

/// Save validation result payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveValidationReport {
    /// Collected diagnostics.
    pub diagnostics: Vec<SaveValidationDiagnostic>,
}

impl SaveValidationReport {
    /// Returns `true` when at least one error diagnostic exists.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|issue| issue.severity == SaveValidationSeverity::Error)
    }

    /// Returns `true` when at least one warning diagnostic exists.
    pub fn has_warnings(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|issue| issue.severity == SaveValidationSeverity::Warning)
    }

    fn push_error(
        &mut self,
        code: &'static str,
        path: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.diagnostics.push(SaveValidationDiagnostic {
            severity: SaveValidationSeverity::Error,
            code,
            path: path.into(),
            message: message.into(),
        });
    }

    fn push_warning(
        &mut self,
        code: &'static str,
        path: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.diagnostics.push(SaveValidationDiagnostic {
            severity: SaveValidationSeverity::Warning,
            code,
            path: path.into(),
            message: message.into(),
        });
    }
}

/// Opens and validates a canonical K1 save input path.
pub fn validate_k1_save(input_path: &Path) -> Result<SaveValidationReport, SaveEditorError> {
    let opened = open_save(input_path)?;
    Ok(validate_opened_save(&opened))
}

/// Validates an already-open save model and archive payload.
pub fn validate_opened_save(opened: &OpenedSave) -> SaveValidationReport {
    let mut report = SaveValidationReport::default();

    validate_canonical_field_divergence(&mut report, &opened.model);
    validate_partytable_constraints(&mut report, &opened.model);
    validate_inventory_indices(&mut report, opened);
    validate_character_sources(&mut report, opened);
    validate_door_indices(&mut report, opened);

    report
}

fn validate_canonical_field_divergence(report: &mut SaveValidationReport, model: &SaveEditorModel) {
    if model.nfo.cheat_used != model.party.cheat_used {
        report.push_warning(
            "cheat_flag_diverges",
            "model.nfo.cheat_used",
            "`savenfo.CHEATUSED` diverges from `partytable.PT_CHEAT_USED`; save flow will synchronize to party-table value.",
        );
    }
}

fn validate_partytable_constraints(report: &mut SaveValidationReport, model: &SaveEditorModel) {
    if model.party.members.len() > usize::from(u8::MAX) {
        report.push_error(
            "party_member_count_exceeds_uint8",
            "model.party.members",
            format!(
                "party member count {} exceeds UInt8 storage capacity (255).",
                model.party.members.len()
            ),
        );
    }

    if model.party.available_npcs.len() > K1_PARTY_AVAILABLE_NPC_COUNT {
        report.push_warning(
            "party_available_npc_count_truncated",
            "model.party.available_npcs",
            format!(
                "party available NPC list has {} entries; canonical K1 write path keeps first {}.",
                model.party.available_npcs.len(),
                K1_PARTY_AVAILABLE_NPC_COUNT
            ),
        );
    }
}

fn validate_inventory_indices(report: &mut SaveValidationReport, opened: &OpenedSave) {
    let expected_len = match inventory_item_count(&opened.archive) {
        Ok(Some(length)) => Some(length),
        Ok(None) => {
            report.push_error(
                "missing_inventory_resource",
                "archive.inventory",
                "save archive is missing required `inventory` resource.",
            );
            None
        }
        Err(detail) => {
            report.push_error("invalid_inventory_resource", "archive.inventory", detail);
            None
        }
    };

    let mut seen = BTreeSet::new();
    for (row, item) in opened.model.inventory.iter().enumerate() {
        if !seen.insert(item.index) {
            report.push_warning(
                "duplicate_inventory_index",
                format!("model.inventory[{row}].index"),
                format!(
                    "multiple inventory rows target source index {}; later rows overwrite earlier intent.",
                    item.index
                ),
            );
        }

        if let Some(length) = expected_len {
            if item.index >= length {
                report.push_error(
                    "inventory_index_out_of_range",
                    format!("model.inventory[{row}].index"),
                    format!(
                        "source index {} is out of range for archive item list length {}.",
                        item.index, length
                    ),
                );
            }
        }
    }
}

fn validate_character_sources(report: &mut SaveValidationReport, opened: &OpenedSave) {
    for (row, character) in opened.model.characters.iter().enumerate() {
        validate_character_source(report, opened, row, character);
    }
}

fn validate_character_source(
    report: &mut SaveValidationReport,
    opened: &OpenedSave,
    row: usize,
    character: &CharacterModel,
) {
    let path = format!("model.characters[{row}].source");
    let source = character.source.as_str();

    let Some(module_name) = source.strip_prefix("leader:") else {
        if find_resource_index_opt(&opened.archive, source).is_none() {
            report.push_error(
                "missing_character_resource",
                path,
                format!("character resource `{source}` does not exist in save archive."),
            );
        }
        return;
    };

    if module_name.eq_ignore_ascii_case("pifo") {
        match find_resource_index_opt(&opened.archive, "pifo") {
            Some(index) => {
                match validate_player_list_exists(&opened.archive.resources[index].data, "pifo.ifo")
                {
                    Ok(player_list_len) => {
                        validate_leader_list_index(
                            report,
                            row,
                            character,
                            player_list_len,
                            "pifo.ifo",
                        );
                    }
                    Err(detail) => {
                        report.push_error("invalid_pifo_leader_source", path, detail);
                    }
                }
            }
            None => report.push_error(
                "missing_pifo_resource",
                path,
                "leader source `leader:pifo` requires a `pifo` resource in archive.",
            ),
        }
        return;
    }

    let Some(module_index) = find_resource_index_opt(&opened.archive, module_name) else {
        report.push_error(
            "missing_module_resource",
            path,
            format!("leader source `{source}` targets missing module archive `{module_name}`."),
        );
        return;
    };

    let module_data = &opened.archive.resources[module_index].data;
    let module_archive = match read_save_archive_from_bytes(module_data) {
        Ok(archive) => archive,
        Err(error) => {
            report.push_error(
                "invalid_module_archive",
                path,
                format!("module archive `{module_name}` failed to parse: {error}"),
            );
            return;
        }
    };

    let module_ifo = module_archive
        .resources
        .iter()
        .find(|resource| {
            resource.resource_type.known_type() == Some(ResourceType::Ifo)
                && resource.resref.as_bytes() == b"module"
        })
        .or_else(|| {
            module_archive
                .resources
                .iter()
                .find(|resource| resource.resref.as_bytes() == b"module")
        });

    let Some(module_ifo) = module_ifo else {
        report.push_error(
            "missing_module_ifo",
            path,
            format!("module archive `{module_name}` is missing `module.ifo`."),
        );
        return;
    };

    match validate_player_list_exists(&module_ifo.data, "module.ifo") {
        Ok(player_list_len) => {
            validate_leader_list_index(report, row, character, player_list_len, "module.ifo");
        }
        Err(detail) => {
            report.push_error("invalid_module_leader_source", path, detail);
        }
    }
}

fn validate_door_indices(report: &mut SaveValidationReport, opened: &OpenedSave) {
    let mut module_cache = BTreeMap::<String, Result<usize, String>>::new();

    for (row, door) in opened.model.doors.iter().enumerate() {
        let key = door.module_resref.to_ascii_lowercase();
        let expected = module_cache.entry(key).or_insert_with(|| {
            module_door_count(opened, &door.module_resref).ok_or_else(|| {
                format!(
                    "module archive `{}` not found in save archive.",
                    door.module_resref
                )
            })
        });

        match expected {
            Ok(count) => {
                if door.index >= *count {
                    report.push_error(
                        "door_index_out_of_range",
                        format!("model.doors[{row}].index"),
                        format!(
                            "door source index {} is out of range for module `{}` door list length {}.",
                            door.index, door.module_resref, count
                        ),
                    );
                }
            }
            Err(detail) => {
                report.push_error(
                    "missing_or_invalid_module_doors",
                    format!("model.doors[{row}].module_resref"),
                    detail.clone(),
                );
            }
        }
    }
}

fn inventory_item_count(archive: &rakata_formats::Erf) -> Result<Option<usize>, String> {
    let Some(index) = find_resource_index_opt(archive, "inventory") else {
        return Ok(None);
    };

    let gff = read_gff_from_bytes(&archive.resources[index].data)
        .map_err(|error| format!("failed to parse inventory GFF: {error}"))?;
    match gff.root.field("ItemList") {
        Some(GffValue::List(list)) => Ok(Some(list.len())),
        Some(other) => Err(format!(
            "inventory `ItemList` has invalid type `{}` (expected List).",
            gff_value_type_name(other)
        )),
        None => Err("inventory resource is missing required `ItemList` field.".into()),
    }
}

fn module_door_count(opened: &OpenedSave, module_resref: &str) -> Option<usize> {
    let module_index = find_resource_index_opt(&opened.archive, module_resref)?;
    let module_archive =
        read_save_archive_from_bytes(&opened.archive.resources[module_index].data).ok()?;
    let (_, git_gff) = read_module_git_gff(&module_archive, module_resref)?;
    match git_gff.root.field("Door List") {
        Some(GffValue::List(doors)) => Some(doors.len()),
        _ => None,
    }
}

fn validate_player_list_exists(bytes: &[u8], resource_label: &str) -> Result<usize, String> {
    let gff = read_gff_from_bytes(bytes)
        .map_err(|error| format!("{resource_label} parse failed: {error}"))?;
    let Some(player_list) = leader_list_from_gff(&gff) else {
        return Err(format!(
            "{resource_label} is missing required `Mod_PlayerList`/`PlayerList`."
        ));
    };
    if player_list.is_empty() {
        return Err(format!(
            "{resource_label} has no leader entry in player list."
        ));
    }
    Ok(player_list.len())
}

fn leader_list_from_gff(gff: &Gff) -> Option<&[GffStruct]> {
    match gff.root.field("Mod_PlayerList") {
        Some(GffValue::List(list)) => Some(list.as_slice()),
        Some(_) => None,
        None => match gff.root.field("PlayerList") {
            Some(GffValue::List(list)) => Some(list.as_slice()),
            _ => None,
        },
    }
}

fn validate_leader_list_index(
    report: &mut SaveValidationReport,
    row: usize,
    character: &CharacterModel,
    list_len: usize,
    resource_label: &str,
) {
    let path = format!("model.characters[{row}].leader_list_index");
    match character.leader_list_index {
        Some(index) => {
            if index >= list_len {
                report.push_error(
                    "leader_list_index_out_of_range",
                    path,
                    format!(
                        "leader index {index} exceeds {resource_label} player list length {list_len}."
                    ),
                );
            }
        }
        None => report.push_warning(
            "leader_list_index_missing",
            path,
            format!(
                "leader source defaults to player-list index 0 for `{resource_label}` because no explicit index is set."
            ),
        ),
    }
}

fn gff_value_type_name(value: &GffValue) -> &'static str {
    match value {
        GffValue::UInt8(_) => "UInt8",
        GffValue::Int8(_) => "Int8",
        GffValue::UInt16(_) => "UInt16",
        GffValue::Int16(_) => "Int16",
        GffValue::UInt32(_) => "UInt32",
        GffValue::Int32(_) => "Int32",
        GffValue::UInt64(_) => "UInt64",
        GffValue::Int64(_) => "Int64",
        GffValue::Single(_) => "Single",
        GffValue::Double(_) => "Double",
        GffValue::String(_) => "String",
        GffValue::ResRef(_) => "ResRef",
        GffValue::LocalizedString(_) => "LocalizedString",
        GffValue::StrRef(_) => "StrRef",
        GffValue::Binary(_) => "Binary",
        GffValue::Struct(_) => "Struct",
        GffValue::List(_) => "List",
        GffValue::Vector3(_) => "Vector3",
        GffValue::Vector4(_) => "Vector4",
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
    use rakata_formats::{write_gff_to_vec, Erf, ErfFileType, Gff, GffField, GffStruct, GffValue};

    use crate::model::{
        CharacterModel, DoorModel, GlobalsModel, PartyTableModel, SaveEditorModel, SaveNfoModel,
    };

    use super::super::SaveLayout;
    use super::{validate_opened_save, OpenedSave, SaveValidationSeverity};

    #[test]
    fn detects_party_member_capacity_error() {
        let mut opened = opened_save_fixture();
        opened.model.party.members = (0..300)
            .map(|index| crate::PartyMemberModel {
                member_id: index,
                is_leader: index == 0,
            })
            .collect();

        let report = validate_opened_save(&opened);
        assert!(report.has_errors());
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "party_member_count_exceeds_uint8"
                && diagnostic.severity == SaveValidationSeverity::Error
        }));
    }

    #[test]
    fn warns_for_diverged_cheat_flags() {
        let mut opened = opened_save_fixture();
        opened.model.nfo.cheat_used = true;
        opened.model.party.cheat_used = false;

        let report = validate_opened_save(&opened);
        assert!(report.has_warnings());
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "cheat_flag_diverges"
                && diagnostic.severity == SaveValidationSeverity::Warning
        }));
    }

    #[test]
    fn errors_for_out_of_range_inventory_indices() {
        let mut opened = opened_save_fixture();
        opened.model.inventory = vec![crate::InventoryItemModel {
            index: 5,
            tag: "bad".into(),
            stack_size: 1,
            charges: 0,
            max_charges: 0,
            is_new_item: false,
            upgrades: 0,
        }];

        let report = validate_opened_save(&opened);
        assert!(report.has_errors());
        assert!(report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "inventory_index_out_of_range"));
    }

    #[test]
    fn warns_for_available_npc_overflow() {
        let mut opened = opened_save_fixture();
        opened.model.party.available_npcs = (0..12)
            .map(|_| crate::AvailableNpcModel {
                npc_available: true,
                npc_selectable: true,
            })
            .collect();

        let report = validate_opened_save(&opened);
        assert!(report.has_warnings());
        assert!(report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "party_available_npc_count_truncated"));
    }

    fn opened_save_fixture() -> OpenedSave {
        let inventory_gff = Gff::generic(GffStruct::with_fields(
            -1,
            vec![GffField {
                label: "ItemList"
                    .try_into()
                    .expect("schema keys are statically bound to valid lengths"),
                value: GffValue::List(vec![
                    GffStruct::with_fields(-1, vec![]),
                    GffStruct::with_fields(-1, vec![]),
                ]),
            }],
        ));
        let inventory_bytes = write_gff_to_vec(&inventory_gff).expect("inventory gff should write");

        let mut archive = Erf::new(ErfFileType::Sav);
        archive.push_resource(
            ResRef::new("inventory").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Gff),
            inventory_bytes,
        );

        OpenedSave {
            path: PathBuf::from("/tmp/fake-save"),
            archive,
            model: SaveEditorModel {
                nfo: SaveNfoModel {
                    save_name: "Test".into(),
                    pc_name: None,
                    area_name: "Area".into(),
                    last_module: "module".into(),
                    cheat_used: false,
                    time_played: 0,
                },
                globals: GlobalsModel::default(),
                party: PartyTableModel {
                    credits: 0,
                    party_xp: 0,
                    cheat_used: false,
                    members: Vec::new(),
                    available_npcs: Vec::new(),
                    journal_entries: Vec::new(),
                },
                characters: vec![CharacterModel {
                    source: "leader:module".into(),
                    leader_list_index: Some(0),
                    tag: String::new(),
                    first_name: String::new(),
                }],
                inventory: Vec::new(),
                doors: Vec::<DoorModel>::new(),
            },
            layout: SaveLayout {
                save_dir: PathBuf::from("/tmp/fake-save"),
                savegame_path: PathBuf::from("/tmp/fake-save/savegame.sav"),
                savenfo_path: PathBuf::from("/tmp/fake-save/savenfo.res"),
                globalvars_path: PathBuf::from("/tmp/fake-save/globalvars.res"),
                partytable_path: PathBuf::from("/tmp/fake-save/partytable.res"),
            },
            screenshot: None,
        }
    }
}
