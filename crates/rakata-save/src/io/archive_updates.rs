//! Archive patch routines for mutable save resources.
//!
//! This module applies typed model edits back into inventory/character/door
//! resources stored inside save archives.

use std::collections::BTreeMap;

use rakata_core::ResourceType;
use rakata_formats::{
    read_gff_from_bytes, read_save_archive_from_bytes, write_gff_to_vec, write_save_archive_to_vec,
    GffValue,
};

use crate::model::{CharacterModel, DoorModel};

use super::map_gff::{
    field_mut, find_resource_index_opt, invalid_type, list_field_mut_case_insensitive,
    read_module_git_gff, set_field, set_text_field,
};
use super::{OpenedSave, SaveEditorError};
use rakata_formats::gff_label;

pub(super) fn apply_archive_updates(opened: &mut OpenedSave) -> Result<(), SaveEditorError> {
    update_inventory_archive(opened)?;
    update_characters_archive(opened)?;
    update_doors_archive(opened)?;
    Ok(())
}

fn update_inventory_archive(opened: &mut OpenedSave) -> Result<(), SaveEditorError> {
    let inventory_index = find_resource_index_opt(&opened.archive, "inventory").ok_or(
        SaveEditorError::MissingResource {
            resource: "inventory",
        },
    )?;
    let mut inventory_gff = read_gff_from_bytes(&opened.archive.resources[inventory_index].data)
        .map_err(|source| SaveEditorError::GffParse {
            resource: "inventory",
            source,
        })?;
    let list = match field_mut(&mut inventory_gff.root, "ItemList") {
        Some(GffValue::List(list)) => list,
        Some(other) => return Err(invalid_type("inventory", "ItemList", "List", other)),
        None => {
            return Err(SaveEditorError::MissingField {
                resource: "inventory",
                field: "ItemList",
            });
        }
    };
    for item in &opened.model.inventory {
        let Some(structure) = list.get_mut(item.index) else {
            continue;
        };
        set_field(
            structure,
            gff_label!("Tag"),
            GffValue::String(item.tag.clone()),
        );
        set_field(
            structure,
            gff_label!("StackSize"),
            GffValue::UInt16(item.stack_size),
        );
        set_field(
            structure,
            gff_label!("Charges"),
            GffValue::UInt8(item.charges),
        );
        set_field(
            structure,
            gff_label!("MaxCharges"),
            GffValue::UInt8(item.max_charges),
        );
        set_field(
            structure,
            gff_label!("NewItem"),
            GffValue::UInt8(u8::from(item.is_new_item)),
        );
        set_field(
            structure,
            gff_label!("Upgrades"),
            GffValue::UInt32(item.upgrades),
        );
    }
    opened.archive.resources[inventory_index].data =
        write_gff_to_vec(&inventory_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "inventory",
            source,
        })?;
    Ok(())
}

fn update_characters_archive(opened: &mut OpenedSave) -> Result<(), SaveEditorError> {
    let characters = opened.model.characters.clone();
    for character in &characters {
        if let Some(module) = character.source.strip_prefix("leader:") {
            if module.eq_ignore_ascii_case("pifo") {
                update_pifo_leader(opened, character)?;
            } else {
                update_module_leader(opened, module, character)?;
            }
        } else {
            update_character_resource(opened, &character.source, character)?;
        }
    }
    Ok(())
}

fn update_doors_archive(opened: &mut OpenedSave) -> Result<(), SaveEditorError> {
    if opened.model.doors.is_empty() {
        return Ok(());
    }
    let mut grouped: BTreeMap<String, Vec<DoorModel>> = BTreeMap::new();
    for door in opened.model.doors.clone() {
        grouped
            .entry(door.module_resref.clone())
            .or_default()
            .push(door);
    }
    for (module_resref, doors) in grouped {
        update_module_doors(opened, &module_resref, &doors)?;
    }
    Ok(())
}

fn update_module_doors(
    opened: &mut OpenedSave,
    module_resref: &str,
    doors: &[DoorModel],
) -> Result<(), SaveEditorError> {
    let module_index = find_resource_index_opt(&opened.archive, module_resref).ok_or(
        SaveEditorError::MissingArchiveResource {
            resource: module_resref.to_string(),
        },
    )?;
    let mut module_archive =
        read_save_archive_from_bytes(&opened.archive.resources[module_index].data)?;
    let Some((git_index, mut git_gff)) = read_module_git_gff(&module_archive, module_resref) else {
        return Ok(());
    };
    let list = match field_mut(&mut git_gff.root, "Door List") {
        Some(GffValue::List(list)) => list,
        Some(other) => return Err(invalid_type("module.git", "Door List", "List", other)),
        None => return Ok(()),
    };
    for door in doors {
        let Some(target) = list.get_mut(door.index) else {
            continue;
        };
        set_field(
            target,
            gff_label!("Tag"),
            GffValue::String(door.tag.clone()),
        );
        set_field(
            target,
            gff_label!("Locked"),
            GffValue::UInt8(u8::from(door.locked)),
        );
        set_field(
            target,
            gff_label!("OpenState"),
            GffValue::UInt8(door.open_state),
        );
    }
    module_archive.resources[git_index].data =
        write_gff_to_vec(&git_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "module.git",
            source,
        })?;
    opened.archive.resources[module_index].data = write_save_archive_to_vec(&module_archive)?;
    Ok(())
}

fn update_character_resource(
    opened: &mut OpenedSave,
    resref: &str,
    character: &CharacterModel,
) -> Result<(), SaveEditorError> {
    let index = find_resource_index_opt(&opened.archive, resref).ok_or(
        SaveEditorError::MissingArchiveResource {
            resource: resref.to_string(),
        },
    )?;
    let mut gff = read_gff_from_bytes(&opened.archive.resources[index].data).map_err(|source| {
        SaveEditorError::GffParse {
            resource: "character",
            source,
        }
    })?;
    set_field(
        &mut gff.root,
        gff_label!("Tag"),
        GffValue::String(character.tag.clone()),
    );
    set_text_field(
        &mut gff.root,
        gff_label!("FirstName"),
        &character.first_name,
    );
    opened.archive.resources[index].data =
        write_gff_to_vec(&gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "character",
            source,
        })?;
    Ok(())
}

fn update_module_leader(
    opened: &mut OpenedSave,
    module_resref: &str,
    character: &CharacterModel,
) -> Result<(), SaveEditorError> {
    let module_index = find_resource_index_opt(&opened.archive, module_resref).ok_or(
        SaveEditorError::MissingArchiveResource {
            resource: module_resref.to_string(),
        },
    )?;
    let mut module_archive =
        read_save_archive_from_bytes(&opened.archive.resources[module_index].data)?;
    let module_ifo_index = module_archive
        .resources
        .iter()
        .position(|resource| {
            resource.resource_type.known_type() == Some(ResourceType::Ifo)
                && resource.resref.as_bytes() == b"module"
        })
        .or_else(|| {
            module_archive
                .resources
                .iter()
                .position(|resource| resource.resref.as_bytes() == b"module")
        })
        .ok_or(SaveEditorError::MissingArchiveResource {
            resource: format!("{module_resref}:module"),
        })?;
    let mut module_ifo_gff = read_gff_from_bytes(&module_archive.resources[module_ifo_index].data)
        .map_err(|source| SaveEditorError::GffParse {
            resource: "module.ifo",
            source,
        })?;
    let list = list_field_mut_case_insensitive(
        &mut module_ifo_gff.root,
        &["Mod_PlayerList", "PlayerList"],
    )
    .ok_or(SaveEditorError::MissingField {
        resource: "module.ifo",
        field: "Mod_PlayerList",
    })?;
    let leader_index = character.leader_list_index.unwrap_or(0);
    let Some(leader) = list.get_mut(leader_index) else {
        return Err(SaveEditorError::LeaderListIndexOutOfRange {
            resource: "module.ifo",
            index: leader_index,
            len: list.len(),
        });
    };
    set_field(
        leader,
        gff_label!("Tag"),
        GffValue::String(character.tag.clone()),
    );
    set_text_field(leader, gff_label!("FirstName"), &character.first_name);
    module_archive.resources[module_ifo_index].data =
        write_gff_to_vec(&module_ifo_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "module.ifo",
            source,
        })?;
    opened.archive.resources[module_index].data = write_save_archive_to_vec(&module_archive)?;
    Ok(())
}

fn update_pifo_leader(
    opened: &mut OpenedSave,
    character: &CharacterModel,
) -> Result<(), SaveEditorError> {
    let pifo_index = find_resource_index_opt(&opened.archive, "pifo").ok_or(
        SaveEditorError::MissingArchiveResource {
            resource: "pifo".into(),
        },
    )?;
    let mut pifo_gff =
        read_gff_from_bytes(&opened.archive.resources[pifo_index].data).map_err(|source| {
            SaveEditorError::GffParse {
                resource: "pifo.ifo",
                source,
            }
        })?;
    let list =
        list_field_mut_case_insensitive(&mut pifo_gff.root, &["Mod_PlayerList", "PlayerList"])
            .ok_or(SaveEditorError::MissingField {
                resource: "pifo.ifo",
                field: "Mod_PlayerList",
            })?;
    let leader_index = character.leader_list_index.unwrap_or(0);
    let Some(leader) = list.get_mut(leader_index) else {
        return Err(SaveEditorError::LeaderListIndexOutOfRange {
            resource: "pifo.ifo",
            index: leader_index,
            len: list.len(),
        });
    };
    set_field(
        leader,
        gff_label!("Tag"),
        GffValue::String(character.tag.clone()),
    );
    set_text_field(leader, gff_label!("FirstName"), &character.first_name);
    opened.archive.resources[pifo_index].data =
        write_gff_to_vec(&pifo_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "pifo.ifo",
            source,
        })?;
    Ok(())
}
