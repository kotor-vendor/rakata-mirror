//! Internal save mapping helpers.
//!
//! This module owns typed model <-> GFF transformations and shared IO utilities
//! used by `read` and `write`.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use rakata_core::fs::find_case_insensitive_file;
use rakata_core::ResourceType;
use rakata_formats::{
    read_gff_from_bytes, read_save_archive_from_bytes, read_tga_from_bytes, Erf, Gff,
    GffLocalizedSubstring, GffStruct, GffValue,
};

use crate::model::{
    AvailableNpcModel, BooleanGlobalModel, CharacterModel, DoorModel, GlobalsModel,
    InventoryItemModel, JournalEntryModel, NumberGlobalModel, PartyMemberModel, PartyTableModel,
    SaveNfoModel,
};

use super::{SaveEditorError, SaveScreenshot};
use rakata_formats::gff::GffLabel;
use rakata_formats::gff_label;

const K1_PARTY_AVAILABLE_NPC_COUNT: usize = 9;

pub(super) fn find_resource_index_opt(archive: &Erf, name: &str) -> Option<usize> {
    let name_lower = name.to_ascii_lowercase();
    archive
        .resources
        .iter()
        .position(|resource| resource.resref.as_bytes() == name_lower.as_bytes())
}

pub(super) fn find_file_case_insensitive(
    directory: &Path,
    filename: &'static str,
) -> Result<PathBuf, SaveEditorError> {
    let path =
        find_case_insensitive_file(directory, filename).map_err(|source| SaveEditorError::Io {
            path: directory.to_path_buf(),
            source,
        })?;
    path.ok_or(SaveEditorError::MissingDirectoryFile {
        filename,
        directory: directory.to_path_buf(),
    })
}

pub(super) fn read_screenshot_from_directory(save_dir: &Path) -> Option<SaveScreenshot> {
    let path = find_case_insensitive_file(save_dir, "screen.tga")
        .ok()
        .flatten()?;
    let bytes = fs::read(path).ok()?;
    let tga = read_tga_from_bytes(&bytes).ok()?;
    Some(SaveScreenshot {
        width: usize::from(tga.header.width),
        height: usize::from(tga.header.height),
        rgba_pixels: tga.rgba_pixels,
    })
}

pub(super) fn backup_directory_files(
    save_dir: &Path,
    backup_dir: &Path,
) -> Result<(), SaveEditorError> {
    let entries = fs::read_dir(save_dir).map_err(|source| SaveEditorError::Io {
        path: save_dir.to_path_buf(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| SaveEditorError::Io {
            path: save_dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        backup_file_to_dir(&path, backup_dir)?;
    }
    Ok(())
}

pub(super) fn read_gff_file(path: &Path, resource: &'static str) -> Result<Gff, SaveEditorError> {
    let bytes = fs::read(path).map_err(|source| SaveEditorError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    read_gff_from_bytes(&bytes).map_err(|source| SaveEditorError::GffParse { resource, source })
}

fn backup_file_to_dir(source_path: &Path, backup_dir: &Path) -> Result<(), SaveEditorError> {
    let filename = source_path
        .file_name()
        .ok_or(SaveEditorError::InternalInvariant {
            detail: "source path missing filename",
        })?;
    let destination = backup_dir.join(filename);
    fs::copy(source_path, &destination).map_err(|source| SaveEditorError::Io {
        path: destination,
        source,
    })?;
    Ok(())
}

pub(super) fn parse_nfo(gff: &Gff) -> Result<SaveNfoModel, SaveEditorError> {
    let root = &gff.root;

    Ok(SaveNfoModel {
        save_name: read_optional_string(root, "savenfo", "SAVEGAMENAME")?.unwrap_or_default(),
        pc_name: read_optional_string(root, "savenfo", "PCNAME")?,
        area_name: read_required_string(root, "savenfo", "AREANAME")?,
        last_module: read_required_string(root, "savenfo", "LASTMODULE")?,
        cheat_used: read_required_bool(root, "savenfo", "CHEATUSED")?,
        time_played: read_required_u32(root, "savenfo", "TIMEPLAYED")?,
    })
}

pub(super) fn parse_characters(archive: &Erf, nfo: &SaveNfoModel) -> Vec<CharacterModel> {
    let mut characters = Vec::new();
    // K1 runtime has explicit module-list and pifo loading paths. For save
    // editing, prefer module leader data and fall back to pifo only when
    // module leader data is unavailable.
    if let Some(leader) =
        parse_module_leader(archive, &nfo.last_module).or_else(|| parse_pifo_leader(archive))
    {
        characters.push(leader);
    }

    for resource in &archive.resources {
        let resref_bytes = resource.resref.as_bytes();
        if resref_bytes != b"pc" && !resref_bytes.starts_with(b"availnpc") {
            continue;
        }
        let Ok(gff) = read_gff_from_bytes(&resource.data) else {
            continue;
        };
        let tag = read_optional_string(&gff.root, "character", "Tag")
            .ok()
            .flatten()
            .unwrap_or_default();
        let first_name = read_text_field(&gff.root, "FirstName").unwrap_or_default();
        if let Some(leader) = characters.first() {
            if !leader.tag.is_empty() && leader.tag.eq_ignore_ascii_case(&tag) {
                continue;
            }
        }
        characters.push(CharacterModel {
            source: resource.resref.to_string(),
            leader_list_index: None,
            tag,
            first_name,
        });
    }

    characters
}

fn parse_module_leader(archive: &Erf, module_resref: &str) -> Option<CharacterModel> {
    let module_resref_lower = module_resref.to_ascii_lowercase();
    let module = archive
        .resources
        .iter()
        .find(|resource| resource.resref.as_bytes() == module_resref_lower.as_bytes())?;
    let module_archive = read_save_archive_from_bytes(&module.data).ok()?;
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
        })?;
    let gff = read_gff_from_bytes(&module_ifo.data).ok()?;
    let (leader_index, leader) = read_leader_from_module_ifo_gff(&gff)?;
    let tag = read_optional_string(leader, "module.ifo", "Tag")
        .ok()
        .flatten()
        .unwrap_or_default();
    let first_name = read_text_field(leader, "FirstName").unwrap_or_default();
    Some(CharacterModel {
        source: format!("leader:{module_resref}"),
        leader_list_index: Some(leader_index),
        tag,
        first_name,
    })
}

fn parse_pifo_leader(archive: &Erf) -> Option<CharacterModel> {
    let pifo = archive
        .resources
        .iter()
        .find(|resource| resource.resref.as_bytes() == b"pifo")?;
    let gff = read_gff_from_bytes(&pifo.data).ok()?;
    let (leader_index, leader) = read_leader_from_module_ifo_gff(&gff)?;
    let tag = read_optional_string(leader, "pifo.ifo", "Tag")
        .ok()
        .flatten()
        .unwrap_or_default();
    let first_name = read_text_field(leader, "FirstName").unwrap_or_default();
    Some(CharacterModel {
        source: "leader:pifo".into(),
        leader_list_index: Some(leader_index),
        tag,
        first_name,
    })
}

fn read_leader_from_module_ifo_gff(gff: &Gff) -> Option<(usize, &GffStruct)> {
    let list = list_field_case_insensitive(&gff.root, &["Mod_PlayerList", "PlayerList"])?;
    let index = list
        .iter()
        .position(|entry| matches!(entry.field("Mod_IsPrimaryPlr"), Some(GffValue::UInt8(value)) if *value != 0))
        .unwrap_or(0);
    list.get(index).map(|leader| (index, leader))
}

pub(super) fn parse_inventory(archive: &Erf) -> Result<Vec<InventoryItemModel>, SaveEditorError> {
    let inventory = archive
        .resources
        .iter()
        .find(|resource| resource.resref.as_bytes() == b"inventory")
        .ok_or(SaveEditorError::MissingResource {
            resource: "inventory",
        })?;
    let gff = read_gff_from_bytes(&inventory.data).map_err(|source| SaveEditorError::GffParse {
        resource: "inventory",
        source,
    })?;
    let items = read_required_list(&gff.root, "inventory", "ItemList")?;
    let mut model = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        model.push(InventoryItemModel {
            index,
            tag: read_optional_string(item, "inventory", "Tag")?.unwrap_or_default(),
            stack_size: read_optional_u16(item, "inventory", "StackSize")?.unwrap_or(1),
            charges: read_optional_u8(item, "inventory", "Charges")?.unwrap_or(0),
            max_charges: read_optional_u8(item, "inventory", "MaxCharges")?.unwrap_or(0),
            is_new_item: read_optional_bool(item, "inventory", "NewItem")?.unwrap_or(false),
            upgrades: read_optional_u32(item, "inventory", "Upgrades")?.unwrap_or(0),
        });
    }
    Ok(model)
}

pub(super) fn parse_doors(archive: &Erf, module_resref: &str) -> Vec<DoorModel> {
    let module_resref_lower = module_resref.to_ascii_lowercase();
    let Some(module) = archive
        .resources
        .iter()
        .find(|resource| resource.resref.as_bytes() == module_resref_lower.as_bytes())
    else {
        return Vec::new();
    };
    let Ok(module_archive) = read_save_archive_from_bytes(&module.data) else {
        return Vec::new();
    };
    let Some((_, git_gff)) = read_module_git_gff(&module_archive, module_resref) else {
        return Vec::new();
    };
    let Some(GffValue::List(doors)) = git_gff.root.field("Door List") else {
        return Vec::new();
    };
    doors
        .iter()
        .enumerate()
        .map(|(index, door)| DoorModel {
            module_resref: module_resref.to_string(),
            index,
            tag: read_optional_string(door, "module.git", "Tag")
                .ok()
                .flatten()
                .unwrap_or_default(),
            locked: read_optional_bool(door, "module.git", "Locked")
                .ok()
                .flatten()
                .unwrap_or(false),
            open_state: read_optional_u8(door, "module.git", "OpenState")
                .ok()
                .flatten()
                .unwrap_or(0),
        })
        .collect()
}

pub(super) fn read_module_git_gff(
    module_archive: &Erf,
    preferred_resref: &str,
) -> Option<(usize, Gff)> {
    // K1 runtime consumes module GIT by typed resource family + area/module
    // resref. Save-domain archives frequently store module names with a
    // planetary prefix (for example `lev_m40ac`) while nested typed resources
    // use the area resref (`m40ac`), so we match both canonical forms.
    // TODO(scope): If a downstream compatibility workflow needs broader
    // fallbacks (typed-any or structural), add it as explicit opt-in behavior.
    for (index, resource) in module_archive.resources.iter().enumerate() {
        if resource.resource_type.known_type() != Some(ResourceType::Git)
            || !resource_matches_module_git_resref(resource.resref.as_bytes(), preferred_resref)
        {
            continue;
        }
        let Ok(gff) = read_gff_from_bytes(&resource.data) else {
            continue;
        };
        if matches!(gff.root.field("Door List"), Some(GffValue::List(_))) {
            return Some((index, gff));
        }
    }
    None
}

fn resource_matches_module_git_resref(resource_resref: &[u8], module_resref: &str) -> bool {
    // resource_resref is already lowercase (ResRef stores lowercased bytes), so lowercase module_resref to match.
    let module_lower = module_resref.to_ascii_lowercase();
    if resource_resref == module_lower.as_bytes() {
        return true;
    }

    module_lower
        .split_once('_')
        .is_some_and(|(_, area_resref)| resource_resref == area_resref.as_bytes())
}

pub(super) fn parse_globals(gff: &Gff) -> Result<GlobalsModel, SaveEditorError> {
    let root = &gff.root;
    let number_names = read_name_list(root, "globalvars", "CatNumber")?;
    let number_values = read_required_binary(root, "globalvars", "ValNumber")?;
    if number_names.len() != number_values.len() {
        return Err(SaveEditorError::InvalidGlobalsData {
            detail: format!(
                "CatNumber count ({}) does not match ValNumber byte count ({})",
                number_names.len(),
                number_values.len()
            ),
        });
    }

    let boolean_names = read_name_list(root, "globalvars", "CatBoolean")?;
    let boolean_values = read_required_binary(root, "globalvars", "ValBoolean")?;
    let required_boolean_bytes = boolean_names.len().div_ceil(8);
    if required_boolean_bytes > boolean_values.len() {
        return Err(SaveEditorError::InvalidGlobalsData {
            detail: format!(
                "CatBoolean count ({}) requires {} bytes but ValBoolean has {}",
                boolean_names.len(),
                required_boolean_bytes,
                boolean_values.len()
            ),
        });
    }

    let numbers = number_names
        .into_iter()
        .zip(number_values.iter().copied())
        .map(|(name, value)| NumberGlobalModel { name, value })
        .collect();

    let booleans = boolean_names
        .into_iter()
        .enumerate()
        .map(|(idx, name)| {
            let byte_idx = idx / 8;
            let bit_idx = 7 - (idx % 8);
            let value = (boolean_values[byte_idx] & (1 << bit_idx)) != 0;
            BooleanGlobalModel { name, value }
        })
        .collect();

    Ok(GlobalsModel { numbers, booleans })
}

pub(super) fn parse_partytable(gff: &Gff) -> Result<PartyTableModel, SaveEditorError> {
    let root = &gff.root;

    let mut members = read_optional_list(root, "partytable", "PT_MEMBERS")?
        .map(|entries| {
            entries
                .iter()
                .map(parse_party_member)
                .collect::<Result<Vec<_>, SaveEditorError>>()
        })
        .transpose()?
        .unwrap_or_default();
    if let Some(member_count) = read_optional_u8(root, "partytable", "PT_NUM_MEMBERS")? {
        members.truncate(usize::from(member_count));
    }

    let mut available_npcs = read_optional_list(root, "partytable", "PT_AVAIL_NPCS")?
        .map(|entries| {
            entries
                .iter()
                .map(parse_available_npc)
                .collect::<Result<Vec<_>, SaveEditorError>>()
        })
        .transpose()?
        .unwrap_or_default();
    available_npcs.truncate(K1_PARTY_AVAILABLE_NPC_COUNT);

    let journal_entries = read_optional_list(root, "partytable", "JNL_Entries")?
        .map(|entries| {
            entries
                .iter()
                .map(parse_journal_entry)
                .collect::<Result<Vec<_>, SaveEditorError>>()
        })
        .transpose()?
        .unwrap_or_default();

    Ok(PartyTableModel {
        credits: read_required_u32(root, "partytable", "PT_GOLD")?,
        party_xp: read_required_i32(root, "partytable", "PT_XP_POOL")?,
        cheat_used: read_required_bool(root, "partytable", "PT_CHEAT_USED")?,
        members,
        available_npcs,
        journal_entries,
    })
}

pub(super) fn write_nfo(gff: &mut Gff, model: &SaveNfoModel) {
    let root = &mut gff.root;
    set_field(
        root,
        gff_label!("SAVEGAMENAME"),
        GffValue::String(model.save_name.clone()),
    );
    if let Some(pc_name) = &model.pc_name {
        set_field(
            root,
            gff_label!("PCNAME"),
            GffValue::String(pc_name.clone()),
        );
    } else {
        remove_field(root, "PCNAME");
    }
    set_field(
        root,
        gff_label!("AREANAME"),
        GffValue::String(model.area_name.clone()),
    );
    set_field(
        root,
        gff_label!("LASTMODULE"),
        GffValue::String(model.last_module.clone()),
    );
    set_field(
        root,
        gff_label!("CHEATUSED"),
        GffValue::UInt8(u8::from(model.cheat_used)),
    );
    set_field(
        root,
        gff_label!("TIMEPLAYED"),
        GffValue::UInt32(model.time_played),
    );
}

pub(super) fn write_globals(gff: &mut Gff, model: &GlobalsModel) {
    let root = &mut gff.root;
    let number_names = model
        .numbers
        .iter()
        .map(|entry| make_named_struct(&entry.name))
        .collect::<Vec<_>>();
    let number_values = model
        .numbers
        .iter()
        .map(|entry| entry.value)
        .collect::<Vec<_>>();
    set_field(root, gff_label!("CatNumber"), GffValue::List(number_names));
    set_field(
        root,
        gff_label!("ValNumber"),
        GffValue::Binary(number_values),
    );

    let boolean_names = model
        .booleans
        .iter()
        .map(|entry| make_named_struct(&entry.name))
        .collect::<Vec<_>>();
    let mut boolean_values = vec![0_u8; model.booleans.len().div_ceil(8)];
    for (idx, entry) in model.booleans.iter().enumerate() {
        if !entry.value {
            continue;
        }
        let byte_idx = idx / 8;
        let bit_idx = 7 - (idx % 8);
        boolean_values[byte_idx] |= 1 << bit_idx;
    }
    set_field(
        root,
        gff_label!("CatBoolean"),
        GffValue::List(boolean_names),
    );
    set_field(
        root,
        gff_label!("ValBoolean"),
        GffValue::Binary(boolean_values),
    );
}

pub(super) fn write_partytable(
    gff: &mut Gff,
    model: &PartyTableModel,
) -> Result<(), SaveEditorError> {
    let root = &mut gff.root;
    set_field(root, gff_label!("PT_GOLD"), GffValue::UInt32(model.credits));
    set_field(
        root,
        gff_label!("PT_XP_POOL"),
        GffValue::Int32(model.party_xp),
    );
    set_field(
        root,
        gff_label!("PT_CHEAT_USED"),
        GffValue::UInt8(u8::from(model.cheat_used)),
    );

    let members = model
        .members
        .iter()
        .map(|member| {
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_MEMBER_ID", GffValue::Int32(member.member_id)),
                    gff_field("PT_IS_LEADER", GffValue::UInt8(u8::from(member.is_leader))),
                ],
            )
        })
        .collect::<Vec<_>>();
    let member_count =
        u8::try_from(members.len()).map_err(|_| SaveEditorError::TooManyPartyMembers {
            count: members.len(),
        })?;
    set_field(
        root,
        gff_label!("PT_NUM_MEMBERS"),
        GffValue::UInt8(member_count),
    );
    set_field(root, gff_label!("PT_MEMBERS"), GffValue::List(members));

    let mut available_npcs = model
        .available_npcs
        .iter()
        .take(K1_PARTY_AVAILABLE_NPC_COUNT)
        .cloned()
        .collect::<Vec<_>>();
    available_npcs.resize_with(K1_PARTY_AVAILABLE_NPC_COUNT, AvailableNpcModel::default);
    let available_npcs = available_npcs
        .iter()
        .map(|npc| {
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_NPC_AVAIL", GffValue::UInt8(u8::from(npc.npc_available))),
                    gff_field(
                        "PT_NPC_SELECT",
                        GffValue::UInt8(u8::from(npc.npc_selectable)),
                    ),
                ],
            )
        })
        .collect::<Vec<_>>();
    set_field(
        root,
        gff_label!("PT_AVAIL_NPCS"),
        GffValue::List(available_npcs),
    );

    let journal_entries = model
        .journal_entries
        .iter()
        .map(|entry| {
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("JNL_PlotID", GffValue::String(entry.plot_id.clone())),
                    gff_field("JNL_State", GffValue::Int32(entry.state)),
                    gff_field("JNL_Time", GffValue::UInt32(entry.time)),
                    gff_field("JNL_Date", GffValue::UInt32(entry.date)),
                ],
            )
        })
        .collect::<Vec<_>>();
    set_field(
        root,
        gff_label!("JNL_Entries"),
        GffValue::List(journal_entries),
    );

    Ok(())
}

fn parse_party_member(entry: &GffStruct) -> Result<PartyMemberModel, SaveEditorError> {
    Ok(PartyMemberModel {
        member_id: read_required_i32(entry, "partytable/PT_MEMBERS", "PT_MEMBER_ID")?,
        is_leader: read_required_bool(entry, "partytable/PT_MEMBERS", "PT_IS_LEADER")?,
    })
}

fn parse_available_npc(entry: &GffStruct) -> Result<AvailableNpcModel, SaveEditorError> {
    Ok(AvailableNpcModel {
        npc_available: read_required_bool(entry, "partytable/PT_AVAIL_NPCS", "PT_NPC_AVAIL")?,
        npc_selectable: read_required_bool(entry, "partytable/PT_AVAIL_NPCS", "PT_NPC_SELECT")?,
    })
}

fn parse_journal_entry(entry: &GffStruct) -> Result<JournalEntryModel, SaveEditorError> {
    Ok(JournalEntryModel {
        plot_id: read_required_string(entry, "partytable/JNL_Entries", "JNL_PlotID")?,
        state: read_required_i32(entry, "partytable/JNL_Entries", "JNL_State")?,
        date: read_required_u32(entry, "partytable/JNL_Entries", "JNL_Date")?,
        time: read_required_u32(entry, "partytable/JNL_Entries", "JNL_Time")?,
    })
}

fn read_name_list(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<Vec<String>, SaveEditorError> {
    let entries = read_required_list(root, resource, field)?;
    entries
        .iter()
        .map(|entry| read_required_string(entry, resource, "Name"))
        .collect()
}

fn read_required_string(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<String, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::String(value)) => Ok(value.clone()),
        Some(other) => Err(invalid_type(resource, field, "String", other)),
        None => Err(SaveEditorError::MissingField { resource, field }),
    }
}

fn read_optional_string(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<Option<String>, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::String(value)) => Ok(Some(value.clone())),
        Some(other) => Err(invalid_type(resource, field, "String", other)),
        None => Ok(None),
    }
}

fn read_required_bool(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<bool, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::UInt8(value)) => Ok(*value != 0),
        Some(other) => Err(invalid_type(resource, field, "UInt8", other)),
        None => Err(SaveEditorError::MissingField { resource, field }),
    }
}

fn read_required_u32(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<u32, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::UInt32(value)) => Ok(*value),
        Some(GffValue::Int32(value)) if *value >= 0 => {
            Ok(u32::try_from(*value).expect("non-negative i32 fits u32"))
        }
        Some(other) => Err(invalid_type(resource, field, "UInt32", other)),
        None => Err(SaveEditorError::MissingField { resource, field }),
    }
}

fn read_optional_u32(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<Option<u32>, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::UInt32(value)) => Ok(Some(*value)),
        Some(GffValue::Int32(value)) if *value >= 0 => Ok(Some(
            u32::try_from(*value).expect("non-negative i32 fits u32"),
        )),
        Some(other) => Err(invalid_type(resource, field, "UInt32", other)),
        None => Ok(None),
    }
}

fn read_optional_u16(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<Option<u16>, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::UInt16(value)) => Ok(Some(*value)),
        Some(GffValue::UInt32(value)) => {
            u16::try_from(*value)
                .map(Some)
                .map_err(|_| SaveEditorError::InvalidFieldType {
                    resource,
                    field,
                    expected: "UInt16",
                    actual: "UInt32(out_of_range)",
                })
        }
        Some(GffValue::Int32(value)) if *value >= 0 => {
            u16::try_from(u32::try_from(*value).expect("non-negative i32 fits u32"))
                .map(Some)
                .map_err(|_| SaveEditorError::InvalidFieldType {
                    resource,
                    field,
                    expected: "UInt16",
                    actual: "Int32(out_of_range)",
                })
        }
        Some(other) => Err(invalid_type(resource, field, "UInt16", other)),
        None => Ok(None),
    }
}

fn read_optional_u8(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<Option<u8>, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::UInt8(value)) => Ok(Some(*value)),
        Some(GffValue::UInt16(value)) => {
            u8::try_from(*value)
                .map(Some)
                .map_err(|_| SaveEditorError::InvalidFieldType {
                    resource,
                    field,
                    expected: "UInt8",
                    actual: "UInt16(out_of_range)",
                })
        }
        Some(GffValue::UInt32(value)) => {
            u8::try_from(*value)
                .map(Some)
                .map_err(|_| SaveEditorError::InvalidFieldType {
                    resource,
                    field,
                    expected: "UInt8",
                    actual: "UInt32(out_of_range)",
                })
        }
        Some(other) => Err(invalid_type(resource, field, "UInt8", other)),
        None => Ok(None),
    }
}

fn read_optional_bool(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<Option<bool>, SaveEditorError> {
    match read_optional_u8(root, resource, field)? {
        Some(value) => Ok(Some(value != 0)),
        None => Ok(None),
    }
}

fn read_required_i32(
    root: &GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<i32, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::Int32(value)) => Ok(*value),
        Some(GffValue::UInt32(value)) => {
            i32::try_from(*value).map_err(|_| SaveEditorError::InvalidFieldType {
                resource,
                field,
                expected: "Int32",
                actual: "UInt32(out_of_range)",
            })
        }
        Some(other) => Err(invalid_type(resource, field, "Int32", other)),
        None => Err(SaveEditorError::MissingField { resource, field }),
    }
}

fn read_text_field(root: &GffStruct, field: &'static str) -> Option<String> {
    match root.field(field) {
        Some(GffValue::String(value)) => Some(value.clone()),
        Some(GffValue::LocalizedString(loc)) => loc
            .substrings
            .iter()
            .map(|value| value.text.trim())
            .find(|text| !text.is_empty())
            .map(ToOwned::to_owned),
        _ => None,
    }
}

pub(super) fn set_text_field(root: &mut GffStruct, label: GffLabel, value: &str) {
    match field_mut(root, label.as_str()) {
        Some(GffValue::String(text)) => *text = value.to_string(),
        Some(GffValue::LocalizedString(loc)) => {
            if let Some(first) = loc.substrings.first_mut() {
                first.text = value.to_string();
            } else {
                loc.substrings.push(GffLocalizedSubstring {
                    string_id: 0,
                    text: value.to_string(),
                });
            }
        }
        Some(slot) => {
            *slot = GffValue::String(value.to_string());
        }
        None => {
            set_field(root, label, GffValue::String(value.to_string()));
        }
    }
}

pub(super) fn field_mut<'a>(root: &'a mut GffStruct, label: &str) -> Option<&'a mut GffValue> {
    root.fields
        .iter_mut()
        .find(|field| field.label == label)
        .map(|field| &mut field.value)
}

fn list_field_case_insensitive<'a>(
    root: &'a GffStruct,
    labels: &[&str],
) -> Option<&'a [GffStruct]> {
    root.fields.iter().find_map(|field| {
        if !labels
            .iter()
            .any(|label| field.label.as_str().eq_ignore_ascii_case(label))
        {
            return None;
        }
        match &field.value {
            GffValue::List(list) => Some(list.as_slice()),
            _ => None,
        }
    })
}

pub(super) fn list_field_mut_case_insensitive<'a>(
    root: &'a mut GffStruct,
    labels: &[&str],
) -> Option<&'a mut Vec<GffStruct>> {
    root.fields.iter_mut().find_map(|field| {
        if !labels
            .iter()
            .any(|label| field.label.as_str().eq_ignore_ascii_case(label))
        {
            return None;
        }
        match &mut field.value {
            GffValue::List(list) => Some(list),
            _ => None,
        }
    })
}

fn read_required_list<'a>(
    root: &'a GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<&'a [GffStruct], SaveEditorError> {
    match root.field(field) {
        Some(GffValue::List(value)) => Ok(value.as_slice()),
        Some(other) => Err(invalid_type(resource, field, "List", other)),
        None => Err(SaveEditorError::MissingField { resource, field }),
    }
}

fn read_optional_list<'a>(
    root: &'a GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<Option<&'a [GffStruct]>, SaveEditorError> {
    match root.field(field) {
        Some(GffValue::List(value)) => Ok(Some(value.as_slice())),
        Some(other) => Err(invalid_type(resource, field, "List", other)),
        None => Ok(None),
    }
}

fn read_required_binary<'a>(
    root: &'a GffStruct,
    resource: &'static str,
    field: &'static str,
) -> Result<&'a [u8], SaveEditorError> {
    match root.field(field) {
        Some(GffValue::Binary(value)) => Ok(value.as_slice()),
        Some(other) => Err(invalid_type(resource, field, "Binary", other)),
        None => Err(SaveEditorError::MissingField { resource, field }),
    }
}

fn make_named_struct(name: &str) -> GffStruct {
    GffStruct::with_fields(
        -1,
        vec![gff_field("Name", GffValue::String(name.to_string()))],
    )
}

fn gff_field(label: &'static str, value: GffValue) -> rakata_formats::GffField {
    rakata_formats::GffField {
        label: label
            .try_into()
            .expect("hardcoded string literal is a valid GFF label"),
        value,
    }
}

pub(super) fn set_field(root: &mut GffStruct, label: GffLabel, value: GffValue) {
    if let Some(field) = root.fields.iter_mut().find(|field| field.label == label) {
        field.value = value;
    } else {
        root.push_field(label, value);
    }
}

fn remove_field(root: &mut GffStruct, label: &'static str) {
    root.fields.retain(|field| field.label != label);
}

pub(super) fn invalid_type(
    resource: &'static str,
    field: &'static str,
    expected: &'static str,
    got: &GffValue,
) -> SaveEditorError {
    SaveEditorError::InvalidFieldType {
        resource,
        field,
        expected,
        actual: type_name(got),
    }
}

fn type_name(value: &GffValue) -> &'static str {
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
        GffValue::Binary(_) => "Binary",
        GffValue::Struct(_) => "Struct",
        GffValue::List(_) => "List",
        GffValue::Vector4(_) => "Vector4",
        GffValue::Vector3(_) => "Vector3",
    }
}

pub(super) fn make_backup_dir(save_dir: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    save_dir.join(format!("rakata-saveeditor-backup-{stamp}"))
}
