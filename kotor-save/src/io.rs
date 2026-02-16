use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use kotor_formats::{
    read_gff_from_bytes, read_save_archive_from_bytes, read_tga_from_bytes, write_gff_to_vec,
    write_save_archive_to_vec, Erf, ErfBinaryError, Gff, GffBinaryError, GffLocalizedSubstring,
    GffStruct, GffValue,
};
use thiserror::Error;

use crate::model::{
    AvailableNpcModel, BooleanGlobalModel, CharacterModel, DoorModel, GlobalsModel,
    InventoryItemModel, JournalEntryModel, NumberGlobalModel, PartyMemberModel, PartyTableModel,
    SaveEditorModel, SaveNfoModel,
};

/// Opened save state and editable model.
#[derive(Debug)]
pub struct OpenedSave {
    /// Input path used to open the save.
    pub path: PathBuf,
    /// Canonical save archive (`savegame.sav`).
    pub archive: Erf,
    /// Embedded `savenfo` index for single-file layouts.
    pub savenfo_index: Option<usize>,
    /// Embedded `globalvars` index for single-file layouts.
    pub globalvars_index: Option<usize>,
    /// Embedded `partytable` index for single-file layouts.
    pub partytable_index: Option<usize>,
    /// Editable typed model.
    pub model: SaveEditorModel,
    /// Save layout metadata.
    pub layout: SaveLayout,
    /// Optional screenshot preview payload.
    pub screenshot: Option<SaveScreenshot>,
}

/// Backing save layout.
#[derive(Debug, Clone)]
pub enum SaveLayout {
    /// Single archive save.
    EmbeddedInSav,
    /// Directory save with sidecars.
    Directory {
        /// Save directory root.
        save_dir: PathBuf,
        /// Path to `savegame.sav`.
        savegame_path: PathBuf,
        /// Path to `savenfo.res`.
        savenfo_path: PathBuf,
        /// Path to `globalvars.res`.
        globalvars_path: PathBuf,
        /// Path to `partytable.res`.
        partytable_path: PathBuf,
    },
}

/// Decoded save screenshot preview.
#[derive(Debug, Clone)]
pub struct SaveScreenshot {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// RGBA8 pixel data.
    pub rgba_pixels: Vec<u8>,
}

/// Open a K1 save from `.sav`, `savegame.sav`, or split save directory.
pub fn open_save(input_path: &Path) -> Result<OpenedSave, SaveEditorError> {
    if input_path.is_dir() {
        return open_save_directory_layout(input_path, input_path.to_path_buf());
    }

    let bytes = fs::read(input_path).map_err(|source| SaveEditorError::Io {
        path: input_path.to_path_buf(),
        source,
    })?;
    let archive = read_save_archive_from_bytes(&bytes)?;
    let savenfo_index = find_resource_index_opt(&archive, "savenfo");
    let globalvars_index = find_resource_index_opt(&archive, "globalvars");
    let partytable_index = find_resource_index_opt(&archive, "partytable");

    if let (Some(savenfo_index), Some(globalvars_index), Some(partytable_index)) =
        (savenfo_index, globalvars_index, partytable_index)
    {
        let savenfo_gff =
            read_gff_from_bytes(&archive.resources[savenfo_index].data).map_err(|source| {
                SaveEditorError::GffParse {
                    resource: "savenfo",
                    source,
                }
            })?;
        let globals_gff =
            read_gff_from_bytes(&archive.resources[globalvars_index].data).map_err(|source| {
                SaveEditorError::GffParse {
                    resource: "globalvars",
                    source,
                }
            })?;
        let partytable_gff = read_gff_from_bytes(&archive.resources[partytable_index].data)
            .map_err(|source| SaveEditorError::GffParse {
                resource: "partytable",
                source,
            })?;

        let nfo = parse_nfo(&savenfo_gff)?;
        let model = SaveEditorModel {
            characters: parse_characters(&archive, &nfo),
            inventory: parse_inventory(&archive)?,
            doors: parse_doors(&archive, &nfo.last_module),
            nfo,
            globals: parse_globals(&globals_gff)?,
            party: parse_partytable(&partytable_gff)?,
        };
        let screenshot = read_screenshot_from_archive(&archive);

        return Ok(OpenedSave {
            path: input_path.to_path_buf(),
            archive,
            savenfo_index: Some(savenfo_index),
            globalvars_index: Some(globalvars_index),
            partytable_index: Some(partytable_index),
            model,
            layout: SaveLayout::EmbeddedInSav,
            screenshot,
        });
    }

    if let Some(filename) = input_path.file_name().and_then(|name| name.to_str()) {
        if filename.eq_ignore_ascii_case("savegame.sav") {
            let save_dir = input_path.parent().ok_or(SaveEditorError::NoParent {
                path: input_path.to_path_buf(),
            })?;
            return open_save_directory_layout(save_dir, input_path.to_path_buf());
        }
    }

    if savenfo_index.is_none() {
        return Err(SaveEditorError::MissingResource {
            resource: "savenfo",
        });
    }
    if globalvars_index.is_none() {
        return Err(SaveEditorError::MissingResource {
            resource: "globalvars",
        });
    }
    Err(SaveEditorError::MissingResource {
        resource: "partytable",
    })
}

fn open_save_directory_layout(
    save_dir: &Path,
    display_path: PathBuf,
) -> Result<OpenedSave, SaveEditorError> {
    let savegame_path = find_file_case_insensitive(save_dir, "savegame.sav")?;
    let savenfo_path = find_file_case_insensitive(save_dir, "savenfo.res")?;
    let globalvars_path = find_file_case_insensitive(save_dir, "globalvars.res")?;
    let partytable_path = find_file_case_insensitive(save_dir, "partytable.res")?;

    let archive_bytes = fs::read(&savegame_path).map_err(|source| SaveEditorError::Io {
        path: savegame_path.clone(),
        source,
    })?;
    let archive = read_save_archive_from_bytes(&archive_bytes)?;

    let savenfo_gff = read_gff_file(&savenfo_path, "savenfo")?;
    let globals_gff = read_gff_file(&globalvars_path, "globalvars")?;
    let partytable_gff = read_gff_file(&partytable_path, "partytable")?;

    let nfo = parse_nfo(&savenfo_gff)?;
    let model = SaveEditorModel {
        characters: parse_characters(&archive, &nfo),
        inventory: parse_inventory(&archive)?,
        doors: parse_doors(&archive, &nfo.last_module),
        nfo,
        globals: parse_globals(&globals_gff)?,
        party: parse_partytable(&partytable_gff)?,
    };

    Ok(OpenedSave {
        path: display_path,
        archive,
        savenfo_index: None,
        globalvars_index: None,
        partytable_index: None,
        model,
        layout: SaveLayout::Directory {
            save_dir: save_dir.to_path_buf(),
            savegame_path,
            savenfo_path,
            globalvars_path,
            partytable_path,
        },
        screenshot: read_screenshot_from_directory(save_dir),
    })
}

/// Reload the current save from disk.
pub fn reload(opened: &OpenedSave) -> Result<OpenedSave, SaveEditorError> {
    open_save(&opened.path)
}

/// Save the edited model in place and create a backup.
pub fn save_in_place_with_backup(opened: &mut OpenedSave) -> Result<PathBuf, SaveEditorError> {
    let layout = opened.layout.clone();
    match layout {
        SaveLayout::EmbeddedInSav => save_embedded_in_sav(opened),
        SaveLayout::Directory {
            save_dir,
            savegame_path,
            savenfo_path,
            globalvars_path,
            partytable_path,
        } => save_directory_layout(
            opened,
            &save_dir,
            &savegame_path,
            &savenfo_path,
            &globalvars_path,
            &partytable_path,
        ),
    }
}

fn save_embedded_in_sav(opened: &mut OpenedSave) -> Result<PathBuf, SaveEditorError> {
    let savenfo_index = opened
        .savenfo_index
        .ok_or(SaveEditorError::InternalInvariant {
            detail: "embedded save missing savenfo index",
        })?;
    let globalvars_index = opened
        .globalvars_index
        .ok_or(SaveEditorError::InternalInvariant {
            detail: "embedded save missing globalvars index",
        })?;
    let partytable_index = opened
        .partytable_index
        .ok_or(SaveEditorError::InternalInvariant {
            detail: "embedded save missing partytable index",
        })?;

    normalize_k1_consistency(&mut opened.model);

    let mut savenfo_gff = read_gff_from_bytes(&opened.archive.resources[savenfo_index].data)
        .map_err(|source| SaveEditorError::GffParse {
            resource: "savenfo",
            source,
        })?;
    let mut globals_gff = read_gff_from_bytes(&opened.archive.resources[globalvars_index].data)
        .map_err(|source| SaveEditorError::GffParse {
            resource: "globalvars",
            source,
        })?;
    let mut partytable_gff = read_gff_from_bytes(&opened.archive.resources[partytable_index].data)
        .map_err(|source| SaveEditorError::GffParse {
            resource: "partytable",
            source,
        })?;

    write_nfo(&mut savenfo_gff, &opened.model.nfo);
    write_globals(&mut globals_gff, &opened.model.globals);
    write_partytable(&mut partytable_gff, &opened.model.party)?;

    opened.archive.resources[savenfo_index].data =
        write_gff_to_vec(&savenfo_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "savenfo",
            source,
        })?;
    opened.archive.resources[globalvars_index].data =
        write_gff_to_vec(&globals_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "globalvars",
            source,
        })?;
    opened.archive.resources[partytable_index].data =
        write_gff_to_vec(&partytable_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "partytable",
            source,
        })?;

    apply_archive_updates(opened)?;
    let serialized = write_save_archive_to_vec(&opened.archive)?;
    let backup_path = make_backup_path(&opened.path);
    fs::copy(&opened.path, &backup_path).map_err(|source| SaveEditorError::Io {
        path: backup_path.clone(),
        source,
    })?;
    fs::write(&opened.path, serialized).map_err(|source| SaveEditorError::Io {
        path: opened.path.clone(),
        source,
    })?;

    Ok(backup_path)
}

fn save_directory_layout(
    opened: &mut OpenedSave,
    save_dir: &Path,
    savegame_path: &Path,
    savenfo_path: &Path,
    globalvars_path: &Path,
    partytable_path: &Path,
) -> Result<PathBuf, SaveEditorError> {
    normalize_k1_consistency(&mut opened.model);

    let mut savenfo_gff = read_gff_file(savenfo_path, "savenfo")?;
    let mut globals_gff = read_gff_file(globalvars_path, "globalvars")?;
    let mut partytable_gff = read_gff_file(partytable_path, "partytable")?;
    write_nfo(&mut savenfo_gff, &opened.model.nfo);
    write_globals(&mut globals_gff, &opened.model.globals);
    write_partytable(&mut partytable_gff, &opened.model.party)?;

    let savenfo_bytes =
        write_gff_to_vec(&savenfo_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "savenfo",
            source,
        })?;
    let globalvars_bytes =
        write_gff_to_vec(&globals_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "globalvars",
            source,
        })?;
    let partytable_bytes =
        write_gff_to_vec(&partytable_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "partytable",
            source,
        })?;

    let backup_dir = make_backup_dir(save_dir);
    fs::create_dir_all(&backup_dir).map_err(|source| SaveEditorError::Io {
        path: backup_dir.clone(),
        source,
    })?;
    backup_directory_files(save_dir, &backup_dir)?;

    fs::write(savenfo_path, savenfo_bytes).map_err(|source| SaveEditorError::Io {
        path: savenfo_path.to_path_buf(),
        source,
    })?;
    fs::write(globalvars_path, globalvars_bytes).map_err(|source| SaveEditorError::Io {
        path: globalvars_path.to_path_buf(),
        source,
    })?;
    fs::write(partytable_path, partytable_bytes).map_err(|source| SaveEditorError::Io {
        path: partytable_path.to_path_buf(),
        source,
    })?;

    apply_archive_updates(opened)?;
    let archive_bytes = write_save_archive_to_vec(&opened.archive)?;
    fs::write(savegame_path, &archive_bytes).map_err(|source| SaveEditorError::Io {
        path: savegame_path.to_path_buf(),
        source,
    })?;
    opened.screenshot = read_screenshot_from_directory(save_dir);

    Ok(backup_dir)
}

/// Save backend error.
#[derive(Debug, Error)]
pub enum SaveEditorError {
    /// Filesystem I/O failure.
    #[error("I/O failure for `{path}`: {source}")]
    Io {
        /// Path involved in failure.
        path: PathBuf,
        /// Source I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Archive parse/write failure.
    #[error(transparent)]
    Archive(#[from] ErfBinaryError),
    /// Missing required resource in archive.
    #[error("missing required resource `{resource}` in save archive")]
    MissingResource {
        /// Required resource name.
        resource: &'static str,
    },
    /// Missing required nested resource in archive.
    #[error("missing required resource `{resource}` in save archive")]
    MissingArchiveResource {
        /// Required nested resource name.
        resource: String,
    },
    /// Missing required sidecar file in split save layout.
    #[error("missing required save directory file `{filename}` in `{directory}`")]
    MissingDirectoryFile {
        /// Expected filename.
        filename: &'static str,
        /// Searched directory path.
        directory: PathBuf,
    },
    /// Input path had no parent folder.
    #[error("selected path has no parent directory: `{path}`")]
    NoParent {
        /// Input path lacking a parent.
        path: PathBuf,
    },
    /// GFF parse failure.
    #[error("failed to parse `{resource}` GFF: {source}")]
    GffParse {
        /// Resource label.
        resource: &'static str,
        /// Source parse error.
        #[source]
        source: GffBinaryError,
    },
    /// GFF serialization failure.
    #[error("failed to serialize `{resource}` GFF: {source}")]
    GffWrite {
        /// Resource label.
        resource: &'static str,
        /// Source serialization error.
        #[source]
        source: GffBinaryError,
    },
    /// Missing required field.
    #[error("missing required field `{field}` in `{resource}`")]
    MissingField {
        /// Resource label.
        resource: &'static str,
        /// Field label.
        field: &'static str,
    },
    /// Field type mismatch.
    #[error("invalid type for `{field}` in `{resource}`: expected {expected}, got {actual}")]
    InvalidFieldType {
        /// Resource label.
        resource: &'static str,
        /// Field label.
        field: &'static str,
        /// Expected type.
        expected: &'static str,
        /// Actual type.
        actual: &'static str,
    },
    /// Global-vars structure mismatch.
    #[error("invalid globals data: {detail}")]
    InvalidGlobalsData {
        /// Validation failure detail.
        detail: String,
    },
    /// Party member count exceeds serialized field capacity.
    #[error("party member count exceeds UInt8 capacity: {count}")]
    TooManyPartyMembers {
        /// Count that exceeded serialized limits.
        count: usize,
    },
    /// Internal invariant failure.
    #[error("internal invariant failure: {detail}")]
    InternalInvariant {
        /// Invariant detail.
        detail: &'static str,
    },
}

fn normalize_k1_consistency(model: &mut SaveEditorModel) {
    // K1 policy default: keep mirrored cheat flags in sync before serialization.
    // TODO(scope): verify exact load/write conflict resolution order in native K1 save code.
    let cheat_used = model.nfo.cheat_used || model.party.cheat_used;
    model.nfo.cheat_used = cheat_used;
    model.party.cheat_used = cheat_used;
}

fn find_resource_index_opt(archive: &Erf, name: &str) -> Option<usize> {
    archive
        .resources
        .iter()
        .position(|resource| resource.resref.eq_ignore_ascii_case(name))
}

fn find_file_case_insensitive(
    directory: &Path,
    filename: &'static str,
) -> Result<PathBuf, SaveEditorError> {
    find_file_case_insensitive_opt(directory, filename).ok_or(
        SaveEditorError::MissingDirectoryFile {
            filename,
            directory: directory.to_path_buf(),
        },
    )
}

fn find_file_case_insensitive_opt(directory: &Path, filename: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(directory).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case(filename) {
            return Some(path);
        }
    }
    None
}

fn read_screenshot_from_archive(archive: &Erf) -> Option<SaveScreenshot> {
    let resource = archive
        .resources
        .iter()
        .find(|resource| resource.resref.eq_ignore_ascii_case("screen"))?;
    let tga = read_tga_from_bytes(&resource.data).ok()?;
    Some(SaveScreenshot {
        width: usize::from(tga.header.width),
        height: usize::from(tga.header.height),
        rgba_pixels: tga.rgba_pixels,
    })
}

fn read_screenshot_from_directory(save_dir: &Path) -> Option<SaveScreenshot> {
    let path = find_file_case_insensitive_opt(save_dir, "screen.tga")?;
    let bytes = fs::read(path).ok()?;
    let tga = read_tga_from_bytes(&bytes).ok()?;
    Some(SaveScreenshot {
        width: usize::from(tga.header.width),
        height: usize::from(tga.header.height),
        rgba_pixels: tga.rgba_pixels,
    })
}

fn backup_directory_files(save_dir: &Path, backup_dir: &Path) -> Result<(), SaveEditorError> {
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

fn read_gff_file(path: &Path, resource: &'static str) -> Result<Gff, SaveEditorError> {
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

fn parse_nfo(gff: &Gff) -> Result<SaveNfoModel, SaveEditorError> {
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

fn parse_characters(archive: &Erf, nfo: &SaveNfoModel) -> Vec<CharacterModel> {
    let mut characters = Vec::new();
    if let Some(leader) =
        parse_module_leader(archive, &nfo.last_module).or_else(|| parse_pifo_leader(archive))
    {
        characters.push(leader);
    }

    for resource in &archive.resources {
        let resref = resource.resref.to_ascii_lowercase();
        if resref != "pc" && !resref.starts_with("availnpc") {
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
            source: resource.resref.clone(),
            tag,
            first_name,
        });
    }

    characters
}

fn parse_module_leader(archive: &Erf, module_resref: &str) -> Option<CharacterModel> {
    let module = archive
        .resources
        .iter()
        .find(|resource| resource.resref.eq_ignore_ascii_case(module_resref))?;
    let module_archive = read_save_archive_from_bytes(&module.data).ok()?;
    let module_ifo = module_archive
        .resources
        .iter()
        .find(|resource| resource.resref.eq_ignore_ascii_case("module"))?;
    let gff = read_gff_from_bytes(&module_ifo.data).ok()?;
    let leader = read_leader_from_module_ifo_gff(&gff)?;
    let tag = read_optional_string(leader, "module.ifo", "Tag")
        .ok()
        .flatten()
        .unwrap_or_default();
    let first_name = read_text_field(leader, "FirstName").unwrap_or_default();
    Some(CharacterModel {
        source: format!("leader:{module_resref}"),
        tag,
        first_name,
    })
}

fn parse_pifo_leader(archive: &Erf) -> Option<CharacterModel> {
    let pifo = archive
        .resources
        .iter()
        .find(|resource| resource.resref.eq_ignore_ascii_case("pifo"))?;
    let gff = read_gff_from_bytes(&pifo.data).ok()?;
    let leader = read_leader_from_module_ifo_gff(&gff)?;
    let tag = read_optional_string(leader, "pifo.ifo", "Tag")
        .ok()
        .flatten()
        .unwrap_or_default();
    let first_name = read_text_field(leader, "FirstName").unwrap_or_default();
    Some(CharacterModel {
        source: "leader:pifo".to_string(),
        tag,
        first_name,
    })
}

fn read_leader_from_module_ifo_gff(gff: &Gff) -> Option<&GffStruct> {
    let list = list_field_case_insensitive(&gff.root, &["Mod_PlayerList", "PlayerList"])?;
    list.first()
}

fn parse_inventory(archive: &Erf) -> Result<Vec<InventoryItemModel>, SaveEditorError> {
    let inventory = archive
        .resources
        .iter()
        .find(|resource| resource.resref.eq_ignore_ascii_case("inventory"))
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

fn parse_doors(archive: &Erf, module_resref: &str) -> Vec<DoorModel> {
    let Some(module) = archive
        .resources
        .iter()
        .find(|resource| resource.resref.eq_ignore_ascii_case(module_resref))
    else {
        return Vec::new();
    };
    let Ok(module_archive) = read_save_archive_from_bytes(&module.data) else {
        return Vec::new();
    };
    let Some((_, git_gff)) = read_module_git_gff(&module_archive) else {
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

fn apply_archive_updates(opened: &mut OpenedSave) -> Result<(), SaveEditorError> {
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
        set_field(structure, "Tag", GffValue::String(item.tag.clone()));
        set_field(structure, "StackSize", GffValue::UInt16(item.stack_size));
        set_field(structure, "Charges", GffValue::UInt8(item.charges));
        set_field(structure, "MaxCharges", GffValue::UInt8(item.max_charges));
        set_field(
            structure,
            "NewItem",
            GffValue::UInt8(u8::from(item.is_new_item)),
        );
        set_field(structure, "Upgrades", GffValue::UInt32(item.upgrades));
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
    let mut grouped: std::collections::BTreeMap<String, Vec<DoorModel>> =
        std::collections::BTreeMap::new();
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
    let Some((git_index, mut git_gff)) = read_module_git_gff(&module_archive) else {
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
        set_field(target, "Tag", GffValue::String(door.tag.clone()));
        set_field(target, "Locked", GffValue::UInt8(u8::from(door.locked)));
        set_field(target, "OpenState", GffValue::UInt8(door.open_state));
    }
    module_archive.resources[git_index].data =
        write_gff_to_vec(&git_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "module.git",
            source,
        })?;
    opened.archive.resources[module_index].data = write_save_archive_to_vec(&module_archive)?;
    Ok(())
}

fn read_module_git_gff(module_archive: &Erf) -> Option<(usize, Gff)> {
    for (index, resource) in module_archive.resources.iter().enumerate() {
        let Ok(gff) = read_gff_from_bytes(&resource.data) else {
            continue;
        };
        if matches!(gff.root.field("Door List"), Some(GffValue::List(_))) {
            return Some((index, gff));
        }
    }
    None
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
        "Tag",
        GffValue::String(character.tag.clone()),
    );
    set_text_field(&mut gff.root, "FirstName", &character.first_name);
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
        .position(|resource| resource.resref.eq_ignore_ascii_case("module"))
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
    let Some(leader) = list.first_mut() else {
        return Err(SaveEditorError::MissingField {
            resource: "module.ifo",
            field: "Mod_PlayerList[0]",
        });
    };
    set_field(leader, "Tag", GffValue::String(character.tag.clone()));
    set_text_field(leader, "FirstName", &character.first_name);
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
            resource: "pifo".to_string(),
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
    let Some(leader) = list.first_mut() else {
        return Err(SaveEditorError::MissingField {
            resource: "pifo.ifo",
            field: "Mod_PlayerList[0]",
        });
    };
    set_field(leader, "Tag", GffValue::String(character.tag.clone()));
    set_text_field(leader, "FirstName", &character.first_name);
    opened.archive.resources[pifo_index].data =
        write_gff_to_vec(&pifo_gff).map_err(|source| SaveEditorError::GffWrite {
            resource: "pifo.ifo",
            source,
        })?;
    Ok(())
}

fn parse_globals(gff: &Gff) -> Result<GlobalsModel, SaveEditorError> {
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

fn parse_partytable(gff: &Gff) -> Result<PartyTableModel, SaveEditorError> {
    let root = &gff.root;

    let members = read_optional_list(root, "partytable", "PT_MEMBERS")?
        .map(|entries| {
            entries
                .iter()
                .map(parse_party_member)
                .collect::<Result<Vec<_>, SaveEditorError>>()
        })
        .transpose()?
        .unwrap_or_default();

    let available_npcs = read_optional_list(root, "partytable", "PT_AVAIL_NPCS")?
        .map(|entries| {
            entries
                .iter()
                .map(parse_available_npc)
                .collect::<Result<Vec<_>, SaveEditorError>>()
        })
        .transpose()?
        .unwrap_or_default();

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
        components: read_optional_u32(root, "partytable", "PT_ITEM_COMPONEN")?,
        chemicals: read_optional_u32(root, "partytable", "PT_ITEM_CHEMICAL")?,
    })
}

fn write_nfo(gff: &mut Gff, model: &SaveNfoModel) {
    let root = &mut gff.root;
    set_field(
        root,
        "SAVEGAMENAME",
        GffValue::String(model.save_name.clone()),
    );
    if let Some(pc_name) = &model.pc_name {
        set_field(root, "PCNAME", GffValue::String(pc_name.clone()));
    } else {
        remove_field(root, "PCNAME");
    }
    set_field(root, "AREANAME", GffValue::String(model.area_name.clone()));
    set_field(
        root,
        "LASTMODULE",
        GffValue::String(model.last_module.clone()),
    );
    set_field(
        root,
        "CHEATUSED",
        GffValue::UInt8(u8::from(model.cheat_used)),
    );
    set_field(root, "TIMEPLAYED", GffValue::UInt32(model.time_played));
}

fn write_globals(gff: &mut Gff, model: &GlobalsModel) {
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
    set_field(root, "CatNumber", GffValue::List(number_names));
    set_field(root, "ValNumber", GffValue::Binary(number_values));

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
    set_field(root, "CatBoolean", GffValue::List(boolean_names));
    set_field(root, "ValBoolean", GffValue::Binary(boolean_values));
}

fn write_partytable(gff: &mut Gff, model: &PartyTableModel) -> Result<(), SaveEditorError> {
    let root = &mut gff.root;
    set_field(root, "PT_GOLD", GffValue::UInt32(model.credits));
    set_field(root, "PT_XP_POOL", GffValue::Int32(model.party_xp));
    set_field(
        root,
        "PT_CHEAT_USED",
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
    set_field(root, "PT_NUM_MEMBERS", GffValue::UInt8(member_count));
    set_field(root, "PT_MEMBERS", GffValue::List(members));

    let available_npcs = model
        .available_npcs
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
    set_field(root, "PT_AVAIL_NPCS", GffValue::List(available_npcs));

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
    set_field(root, "JNL_Entries", GffValue::List(journal_entries));

    if let Some(components) = model.components {
        set_field(root, "PT_ITEM_COMPONEN", GffValue::UInt32(components));
    } else {
        remove_field(root, "PT_ITEM_COMPONEN");
    }
    if let Some(chemicals) = model.chemicals {
        set_field(root, "PT_ITEM_CHEMICAL", GffValue::UInt32(chemicals));
    } else {
        remove_field(root, "PT_ITEM_CHEMICAL");
    }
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
        Some(GffValue::Int32(value)) if *value >= 0 => Ok(*value as u32),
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
        Some(GffValue::Int32(value)) if *value >= 0 => Ok(Some(*value as u32)),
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
        Some(GffValue::Int32(value)) if *value >= 0 => u16::try_from(*value as u32)
            .map(Some)
            .map_err(|_| SaveEditorError::InvalidFieldType {
                resource,
                field,
                expected: "UInt16",
                actual: "Int32(out_of_range)",
            }),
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

fn set_text_field(root: &mut GffStruct, label: &'static str, value: &str) {
    match field_mut(root, label) {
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

fn field_mut<'a>(root: &'a mut GffStruct, label: &str) -> Option<&'a mut GffValue> {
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
            .any(|label| field.label.eq_ignore_ascii_case(label))
        {
            return None;
        }
        match &field.value {
            GffValue::List(list) => Some(list.as_slice()),
            _ => None,
        }
    })
}

fn list_field_mut_case_insensitive<'a>(
    root: &'a mut GffStruct,
    labels: &[&str],
) -> Option<&'a mut Vec<GffStruct>> {
    root.fields.iter_mut().find_map(|field| {
        if !labels
            .iter()
            .any(|label| field.label.eq_ignore_ascii_case(label))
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

fn gff_field(label: &'static str, value: GffValue) -> kotor_formats::GffField {
    kotor_formats::GffField {
        label: label.to_string(),
        value,
    }
}

fn set_field(root: &mut GffStruct, label: &'static str, value: GffValue) {
    if let Some(field) = root.fields.iter_mut().find(|field| field.label == label) {
        field.value = value;
    } else {
        root.push_field(label, value);
    }
}

fn remove_field(root: &mut GffStruct, label: &'static str) {
    root.fields.retain(|field| field.label != label);
}

fn invalid_type(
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
        GffValue::StrRef(_) => "StrRef",
    }
}

fn make_backup_path(path: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let filename = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "save.sav".to_string());
    path.with_file_name(format!("{filename}.{stamp}.bak"))
}

fn make_backup_dir(save_dir: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    save_dir.join(format!("kotor-saveeditor-backup-{stamp}"))
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::Path;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use kotor_formats::{
        read_save_archive_from_bytes, write_gff_to_vec, write_save_archive_to_vec,
        write_tga_to_vec, Erf, ErfFileType, Gff, GffStruct, GffValue, Tga,
    };
    use kotor_resource::{ResourceType, ResourceTypeCode};

    use super::{
        gff_field, make_named_struct, open_save, save_in_place_with_backup, AvailableNpcModel,
        JournalEntryModel, PartyMemberModel, SaveEditorError,
    };

    #[test]
    fn gff_extraction_missing_optional_fields_is_supported() {
        let save_path = write_fixture_save(false, false, None).expect("fixture save should write");
        let opened = open_save(&save_path).expect("save should open");

        assert_eq!(opened.model.nfo.pc_name, None);
        assert_eq!(opened.model.globals.numbers.len(), 2);
        assert_eq!(opened.model.globals.booleans.len(), 3);
        assert_eq!(opened.model.party.components, None);
        assert_eq!(opened.model.party.chemicals, None);
        cleanup_file(&save_path);
    }

    #[test]
    fn gff_extraction_invalid_required_field_type_returns_structured_error() {
        let save_path = write_fixture_save(
            true,
            true,
            Some(("PT_GOLD", GffValue::String("bad".into()))),
        )
        .expect("fixture save should write");
        let error = open_save(&save_path).expect_err("open must fail");
        assert!(matches!(
            error,
            SaveEditorError::InvalidFieldType {
                resource: "partytable",
                field: "PT_GOLD",
                ..
            }
        ));
        cleanup_file(&save_path);
    }

    #[test]
    fn write_mapping_uses_expected_gff_field_types() {
        let save_path = write_fixture_save(true, true, None).expect("fixture save should write");
        let mut opened = open_save(&save_path).expect("save should open");

        opened.model.nfo.cheat_used = true;
        opened.model.nfo.time_played = 123_456;
        opened.model.party.credits = 987_654;
        opened.model.party.party_xp = 42;
        opened.model.party.components = Some(17);
        opened.model.party.chemicals = Some(99);

        let _backup = save_in_place_with_backup(&mut opened).expect("save should succeed");

        let bytes = std::fs::read(&save_path).expect("save must be readable");
        let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
        let nfo = parse_resource_gff(&archive, "savenfo");
        let globals = parse_resource_gff(&archive, "globalvars");
        let party = parse_resource_gff(&archive, "partytable");

        assert!(matches!(
            nfo.root.field("CHEATUSED"),
            Some(GffValue::UInt8(1))
        ));
        assert!(matches!(
            nfo.root.field("TIMEPLAYED"),
            Some(GffValue::UInt32(123_456))
        ));
        assert!(matches!(
            party.root.field("PT_GOLD"),
            Some(GffValue::UInt32(987_654))
        ));
        assert!(matches!(
            party.root.field("PT_XP_POOL"),
            Some(GffValue::Int32(42))
        ));
        assert!(matches!(
            globals.root.field("ValBoolean"),
            Some(GffValue::Binary(_))
        ));
        cleanup_file(&save_path);
    }

    #[test]
    fn archive_patch_only_changes_target_resources() {
        let save_path = write_fixture_save(true, true, None).expect("fixture save should write");
        let original_bytes = std::fs::read(&save_path).expect("save must be readable");
        let original_archive =
            read_save_archive_from_bytes(&original_bytes).expect("archive should parse");
        let original_inventory = resource_bytes(&original_archive, "inventory");

        let mut opened = open_save(&save_path).expect("save should open");
        opened.model.nfo.save_name = "Changed Name".to_string();
        save_in_place_with_backup(&mut opened).expect("save should succeed");

        let updated_bytes = std::fs::read(&save_path).expect("save must be readable");
        let updated_archive =
            read_save_archive_from_bytes(&updated_bytes).expect("archive should parse");
        let updated_inventory = resource_bytes(&updated_archive, "inventory");

        assert_eq!(original_inventory, updated_inventory);
        cleanup_file(&save_path);
    }

    #[test]
    fn backup_file_is_created_before_overwrite() {
        let save_path = write_fixture_save(true, true, None).expect("fixture save should write");
        let original_bytes = std::fs::read(&save_path).expect("save must be readable");
        let mut opened = open_save(&save_path).expect("save should open");
        opened.model.nfo.save_name = "Backup Check".to_string();

        let backup_path = save_in_place_with_backup(&mut opened).expect("save should succeed");
        assert!(backup_path.exists());
        let backup_bytes = std::fs::read(backup_path).expect("backup must be readable");

        assert_eq!(backup_bytes, original_bytes);
        cleanup_file(&save_path);
    }

    #[test]
    fn roundtrip_smoke_reopen_observes_persisted_values() {
        let save_path = write_fixture_save(true, true, None).expect("fixture save should write");
        let mut opened = open_save(&save_path).expect("save should open");
        opened.model.nfo.save_name = "RoundtripName".into();
        opened.model.party.credits = 777;
        opened.model.party.party_xp = -123;
        save_in_place_with_backup(&mut opened).expect("save should succeed");

        let reopened = open_save(&save_path).expect("save should open");
        assert_eq!(reopened.model.nfo.save_name, "RoundtripName");
        assert_eq!(reopened.model.party.credits, 777);
        assert_eq!(reopened.model.party.party_xp, -123);
        cleanup_file(&save_path);
    }

    #[test]
    fn opens_split_save_directory_from_file_or_directory_path() {
        let save_dir = write_fixture_split_save().expect("split save fixture should write");
        let savegame_path = save_dir.join("SAVEGAME.sav");

        let opened_from_file = open_save(&savegame_path).expect("split save should open by file");
        assert_eq!(opened_from_file.model.nfo.save_name, "TestSave");
        assert_eq!(opened_from_file.model.party.credits, 1500);

        let opened_from_dir = open_save(&save_dir).expect("split save should open by directory");
        assert_eq!(opened_from_dir.model.nfo.save_name, "TestSave");
        assert_eq!(opened_from_dir.model.party.credits, 1500);

        cleanup_dir(&save_dir);
    }

    #[test]
    fn saves_split_save_directory_and_creates_backup_directory() {
        let save_dir = write_fixture_split_save().expect("split save fixture should write");
        let savegame_path = save_dir.join("SAVEGAME.sav");
        let original_savegame = fs::read(&savegame_path).expect("savegame should be readable");

        let mut opened = open_save(&savegame_path).expect("split save should open");
        opened.model.nfo.save_name = "DirSaveChanged".to_string();
        opened.model.party.credits = 31415;
        let backup_path = save_in_place_with_backup(&mut opened).expect("save should succeed");

        assert!(backup_path.is_dir());
        assert!(contains_case_insensitive_file(&backup_path, "savegame.sav"));
        assert!(contains_case_insensitive_file(&backup_path, "savenfo.res"));
        assert!(contains_case_insensitive_file(
            &backup_path,
            "partytable.res"
        ));
        assert!(contains_case_insensitive_file(
            &backup_path,
            "globalvars.res"
        ));
        assert!(contains_case_insensitive_file(&backup_path, "screen.tga"));

        let backup_savegame = fs::read(find_case_insensitive_file(&backup_path, "savegame.sav"))
            .expect("backup savegame should be readable");
        assert_eq!(backup_savegame, original_savegame);

        let reopened = open_save(&savegame_path).expect("split save should reopen");
        assert_eq!(reopened.model.nfo.save_name, "DirSaveChanged");
        assert_eq!(reopened.model.party.credits, 31415);

        let current_savegame = fs::read(&savegame_path).expect("savegame should be readable");
        assert_eq!(current_savegame, original_savegame);

        cleanup_dir(&save_dir);
    }

    #[test]
    fn split_save_keeps_missing_pcname_and_loads_screen_tga() {
        let save_dir = write_fixture_split_save_missing_pcname().expect("fixture should write");
        let savegame_path = save_dir.join("SAVEGAME.sav");

        let opened = open_save(&savegame_path).expect("split save should open");
        assert_eq!(opened.model.nfo.pc_name, None);
        assert!(opened.screenshot.is_some());
        let screenshot = opened.screenshot.expect("screenshot should exist");
        assert_eq!(screenshot.width, 2);
        assert_eq!(screenshot.height, 2);
        assert_eq!(screenshot.rgba_pixels.len(), 16);

        cleanup_dir(&save_dir);
    }

    #[test]
    #[ignore = "TODO(fixtures): replace synthetic pifo fixture with a verified real save pifo sample"]
    fn falls_back_to_pifo_leader_when_last_module_save_is_missing() {
        let save_path = write_fixture_save_with_pifo_fallback().expect("fixture should write");
        let bytes = fs::read(&save_path).expect("save should be readable");
        let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
        let pifo = parse_resource_gff(&archive, "pifo");
        assert!(matches!(
            pifo.root.field("Mod_PlayerList"),
            Some(GffValue::List(values)) if !values.is_empty()
        ));
        let opened = open_save(&save_path).expect("save should open");

        let leader = opened
            .model
            .characters
            .first()
            .expect("leader should exist");
        assert_eq!(leader.source, "leader:pifo");
        assert_eq!(leader.tag, "PifoLeader");
        assert_eq!(leader.first_name, "PifoName");

        cleanup_file(&save_path);
    }

    #[test]
    #[ignore = "TODO(fixtures): replace synthetic pifo fixture with a verified real save pifo sample"]
    fn save_updates_pifo_leader_when_source_is_pifo() {
        let save_path = write_fixture_save_with_pifo_fallback().expect("fixture should write");
        let bytes = fs::read(&save_path).expect("save should be readable");
        let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
        let pifo = parse_resource_gff(&archive, "pifo");
        assert!(matches!(
            pifo.root.field("Mod_PlayerList"),
            Some(GffValue::List(values)) if !values.is_empty()
        ));
        let mut opened = open_save(&save_path).expect("save should open");
        {
            let leader = opened
                .model
                .characters
                .first_mut()
                .expect("leader should exist");
            leader.tag = "EditedPifoTag".to_string();
            leader.first_name = "EditedPifoName".to_string();
        }
        save_in_place_with_backup(&mut opened).expect("save should succeed");

        let bytes = fs::read(&save_path).expect("save should be readable");
        let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
        let pifo = parse_resource_gff(&archive, "pifo");
        let list = match pifo.root.field("Mod_PlayerList") {
            Some(GffValue::List(list)) => list,
            _ => panic!("pifo missing Mod_PlayerList"),
        };
        let leader = &list[0];
        assert!(matches!(
            leader.field("Tag"),
            Some(GffValue::String(tag)) if tag == "EditedPifoTag"
        ));
        let first_name = super::read_text_field(leader, "FirstName");
        assert_eq!(first_name.as_deref(), Some("EditedPifoName"));

        cleanup_file(&save_path);
    }

    #[test]
    fn globals_roundtrip_writes_bitpacked_boolean_values() {
        let save_path = write_fixture_save(true, false, None).expect("fixture save should write");
        let mut opened = open_save(&save_path).expect("save should open");
        opened.model.globals.numbers[0].value = 9;
        opened.model.globals.booleans[1].value = true;
        opened.model.globals.booleans[2].value = false;
        save_in_place_with_backup(&mut opened).expect("save should succeed");

        let bytes = fs::read(&save_path).expect("save should be readable");
        let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
        let globals = parse_resource_gff(&archive, "globalvars");
        assert!(matches!(
            globals.root.field("ValNumber"),
            Some(GffValue::Binary(values)) if values.as_slice() == [9, 17]
        ));
        assert!(matches!(
            globals.root.field("ValBoolean"),
            Some(GffValue::Binary(values)) if values.as_slice() == [0b1100_0000]
        ));

        cleanup_file(&save_path);
    }

    #[test]
    fn partytable_roundtrip_syncs_member_count_and_lists() {
        let save_path = write_fixture_save(true, false, None).expect("fixture save should write");
        let mut opened = open_save(&save_path).expect("save should open");

        opened.model.party.members.push(PartyMemberModel {
            member_id: 2,
            is_leader: false,
        });
        opened.model.party.available_npcs.push(AvailableNpcModel {
            npc_available: true,
            npc_selectable: true,
        });
        opened.model.party.journal_entries.push(JournalEntryModel {
            plot_id: "tar02".to_string(),
            state: 30,
            date: 111,
            time: 222,
        });
        save_in_place_with_backup(&mut opened).expect("save should succeed");

        let bytes = fs::read(&save_path).expect("save should be readable");
        let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
        let party = parse_resource_gff(&archive, "partytable");

        assert!(matches!(
            party.root.field("PT_NUM_MEMBERS"),
            Some(GffValue::UInt8(3))
        ));
        assert!(matches!(
            party.root.field("PT_MEMBERS"),
            Some(GffValue::List(values)) if values.len() == 3
        ));
        assert!(matches!(
            party.root.field("PT_AVAIL_NPCS"),
            Some(GffValue::List(values)) if values.len() == 3
        ));
        assert!(matches!(
            party.root.field("JNL_Entries"),
            Some(GffValue::List(values)) if values.len() == 2
        ));

        cleanup_file(&save_path);
    }

    fn parse_resource_gff(archive: &Erf, resref: &str) -> Gff {
        let bytes = resource_bytes(archive, resref);
        kotor_formats::read_gff_from_bytes(&bytes).expect("resource gff should parse")
    }

    fn resource_bytes(archive: &Erf, resref: &str) -> Vec<u8> {
        archive
            .resources
            .iter()
            .find(|resource| resource.resref.eq_ignore_ascii_case(resref))
            .map(|resource| resource.data.clone())
            .expect("resource should exist")
    }

    fn write_fixture_save(
        include_pc_name: bool,
        include_k2_crafting: bool,
        party_override: Option<(&'static str, GffValue)>,
    ) -> Result<PathBuf, SaveEditorError> {
        let mut nfo_root = GffStruct::new(-1);
        nfo_root.push_field("SAVEGAMENAME", GffValue::String("TestSave".to_string()));
        if include_pc_name {
            nfo_root.push_field("PCNAME", GffValue::String("Player".to_string()));
        }
        nfo_root.push_field("AREANAME", GffValue::String("Taris".to_string()));
        nfo_root.push_field("LASTMODULE", GffValue::String("tar_m03aa".to_string()));
        nfo_root.push_field("CHEATUSED", GffValue::UInt8(0));
        nfo_root.push_field("TIMEPLAYED", GffValue::UInt32(1000));
        let nfo_gff = Gff::generic(nfo_root);

        let mut party_root = GffStruct::new(-1);
        party_root.push_field("PT_GOLD", GffValue::UInt32(1500));
        party_root.push_field("PT_XP_POOL", GffValue::Int32(22));
        party_root.push_field("PT_CHEAT_USED", GffValue::UInt8(0));
        if include_k2_crafting {
            party_root.push_field("PT_ITEM_COMPONEN", GffValue::UInt32(12));
            party_root.push_field("PT_ITEM_CHEMICAL", GffValue::UInt32(8));
        }
        if let Some((field, value)) = party_override {
            if let Some(existing) = party_root.fields.iter_mut().find(|f| f.label == field) {
                existing.value = value;
            } else {
                party_root.push_field(field, value);
            }
        }
        party_root.push_field(
            "PT_MEMBERS",
            GffValue::List(vec![
                GffStruct::with_fields(
                    -1,
                    vec![
                        gff_field("PT_MEMBER_ID", GffValue::Int32(0)),
                        gff_field("PT_IS_LEADER", GffValue::UInt8(1)),
                    ],
                ),
                GffStruct::with_fields(
                    -1,
                    vec![
                        gff_field("PT_MEMBER_ID", GffValue::Int32(1)),
                        gff_field("PT_IS_LEADER", GffValue::UInt8(0)),
                    ],
                ),
            ]),
        );
        party_root.push_field("PT_NUM_MEMBERS", GffValue::UInt8(2));
        party_root.push_field(
            "PT_AVAIL_NPCS",
            GffValue::List(vec![
                GffStruct::with_fields(
                    -1,
                    vec![
                        gff_field("PT_NPC_AVAIL", GffValue::UInt8(1)),
                        gff_field("PT_NPC_SELECT", GffValue::UInt8(1)),
                    ],
                ),
                GffStruct::with_fields(
                    -1,
                    vec![
                        gff_field("PT_NPC_AVAIL", GffValue::UInt8(1)),
                        gff_field("PT_NPC_SELECT", GffValue::UInt8(0)),
                    ],
                ),
            ]),
        );
        party_root.push_field(
            "JNL_Entries",
            GffValue::List(vec![GffStruct::with_fields(
                -1,
                vec![
                    gff_field("JNL_PlotID", GffValue::String("tat17".to_string())),
                    gff_field("JNL_State", GffValue::Int32(20)),
                    gff_field("JNL_Date", GffValue::UInt32(1_234)),
                    gff_field("JNL_Time", GffValue::UInt32(5_678)),
                ],
            )]),
        );
        let party_gff = Gff::generic(party_root);

        let mut globals_root = GffStruct::new(-1);
        globals_root.push_field(
            "CatNumber",
            GffValue::List(vec![
                make_named_struct("K_CURRENT_PLANET"),
                make_named_struct("K_SUPERLEVEL"),
            ]),
        );
        globals_root.push_field("ValNumber", GffValue::Binary(vec![2, 17]));
        globals_root.push_field(
            "CatBoolean",
            GffValue::List(vec![
                make_named_struct("K_TARIS_SITH_BASE"),
                make_named_struct("K_BASTILA_JOINED"),
                make_named_struct("K_STAR_FORGE_UNLOCKED"),
            ]),
        );
        globals_root.push_field("ValBoolean", GffValue::Binary(vec![0b1010_0000]));
        let globals_gff = Gff::generic(globals_root);

        let mut archive = Erf::new(ErfFileType::Mod);
        let gff_type = ResourceTypeCode::from(ResourceType::Gff);
        archive.push_resource_with_type(
            "savenfo",
            gff_type,
            write_gff_to_vec(&nfo_gff).expect("nfo gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "globalvars",
            gff_type,
            write_gff_to_vec(&globals_gff).expect("globals gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "partytable",
            gff_type,
            write_gff_to_vec(&party_gff).expect("party gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "inventory",
            gff_type,
            write_gff_to_vec(&make_fixture_inventory_gff())
                .expect("inventory gff serialization should succeed"),
        );

        let bytes = write_save_archive_to_vec(&archive).expect("save archive serialization");
        let path = unique_temp_path("fixture.sav");
        fs::write(&path, bytes).map_err(|source| SaveEditorError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    }

    fn write_fixture_save_with_pifo_fallback() -> Result<PathBuf, SaveEditorError> {
        let mut nfo_root = GffStruct::new(-1);
        nfo_root.push_field("SAVEGAMENAME", GffValue::String("TestSave".to_string()));
        nfo_root.push_field("AREANAME", GffValue::String("Taris".to_string()));
        nfo_root.push_field("LASTMODULE", GffValue::String("missing_module".to_string()));
        nfo_root.push_field("CHEATUSED", GffValue::UInt8(0));
        nfo_root.push_field("TIMEPLAYED", GffValue::UInt32(1000));
        let nfo_gff = Gff::generic(nfo_root);

        let mut party_root = GffStruct::new(-1);
        party_root.push_field("PT_GOLD", GffValue::UInt32(1500));
        party_root.push_field("PT_XP_POOL", GffValue::Int32(22));
        party_root.push_field("PT_CHEAT_USED", GffValue::UInt8(0));
        party_root.push_field("PT_MEMBERS", GffValue::List(vec![]));
        party_root.push_field("PT_NUM_MEMBERS", GffValue::UInt8(0));
        party_root.push_field("PT_AVAIL_NPCS", GffValue::List(vec![]));
        party_root.push_field("JNL_Entries", GffValue::List(vec![]));
        let party_gff = Gff::generic(party_root);

        let mut globals_root = GffStruct::new(-1);
        globals_root.push_field("CatNumber", GffValue::List(vec![]));
        globals_root.push_field("ValNumber", GffValue::Binary(vec![]));
        globals_root.push_field("CatBoolean", GffValue::List(vec![]));
        globals_root.push_field("ValBoolean", GffValue::Binary(vec![]));
        let globals_gff = Gff::generic(globals_root);

        let pifo_gff = Gff::generic(GffStruct::with_fields(
            -1,
            vec![
                gff_field("Dummy", GffValue::UInt8(0)),
                gff_field(
                    "Mod_PlayerList",
                    GffValue::List(vec![GffStruct::with_fields(
                        0,
                        vec![
                            gff_field("Tag", GffValue::String("PifoLeader".to_string())),
                            gff_field("FirstName", GffValue::String("PifoName".to_string())),
                        ],
                    )]),
                ),
            ],
        ));

        let mut archive = Erf::new(ErfFileType::Mod);
        let gff_type = ResourceTypeCode::from(ResourceType::Gff);
        archive.push_resource_with_type(
            "savenfo",
            gff_type,
            write_gff_to_vec(&nfo_gff).expect("nfo gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "globalvars",
            gff_type,
            write_gff_to_vec(&globals_gff).expect("globals gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "partytable",
            gff_type,
            write_gff_to_vec(&party_gff).expect("party gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "inventory",
            gff_type,
            write_gff_to_vec(&make_fixture_inventory_gff())
                .expect("inventory gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "pifo",
            gff_type,
            write_gff_to_vec(&pifo_gff).expect("pifo gff serialization should succeed"),
        );

        let bytes = write_save_archive_to_vec(&archive).expect("save archive serialization");
        let path = unique_temp_path("fixture-pifo.sav");
        fs::write(&path, bytes).map_err(|source| SaveEditorError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    }

    fn write_fixture_split_save() -> Result<PathBuf, SaveEditorError> {
        let save_dir = unique_temp_path("split-save");
        fs::create_dir_all(&save_dir).map_err(|source| SaveEditorError::Io {
            path: save_dir.clone(),
            source,
        })?;

        let mut nfo_root = GffStruct::new(-1);
        nfo_root.push_field("SAVEGAMENAME", GffValue::String("TestSave".to_string()));
        nfo_root.push_field("PCNAME", GffValue::String("Player".to_string()));
        nfo_root.push_field("AREANAME", GffValue::String("Taris".to_string()));
        nfo_root.push_field("LASTMODULE", GffValue::String("tar_m03aa".to_string()));
        nfo_root.push_field("CHEATUSED", GffValue::UInt8(0));
        nfo_root.push_field("TIMEPLAYED", GffValue::UInt32(1000));
        let nfo_gff = Gff::generic(nfo_root);

        let mut party_root = GffStruct::new(-1);
        party_root.push_field("PT_GOLD", GffValue::UInt32(1500));
        party_root.push_field("PT_XP_POOL", GffValue::Int32(22));
        party_root.push_field("PT_CHEAT_USED", GffValue::UInt8(0));
        party_root.push_field("PT_ITEM_COMPONEN", GffValue::UInt32(12));
        party_root.push_field("PT_ITEM_CHEMICAL", GffValue::UInt32(8));
        party_root.push_field(
            "PT_MEMBERS",
            GffValue::List(vec![GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_MEMBER_ID", GffValue::Int32(0)),
                    gff_field("PT_IS_LEADER", GffValue::UInt8(1)),
                ],
            )]),
        );
        party_root.push_field("PT_NUM_MEMBERS", GffValue::UInt8(1));
        party_root.push_field(
            "PT_AVAIL_NPCS",
            GffValue::List(vec![GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_NPC_AVAIL", GffValue::UInt8(1)),
                    gff_field("PT_NPC_SELECT", GffValue::UInt8(1)),
                ],
            )]),
        );
        party_root.push_field("JNL_Entries", GffValue::List(vec![]));
        let party_gff = Gff::generic(party_root);

        let mut globals_root = GffStruct::new(-1);
        globals_root.push_field(
            "CatNumber",
            GffValue::List(vec![make_named_struct("K_CURRENT_PLANET")]),
        );
        globals_root.push_field("ValNumber", GffValue::Binary(vec![1]));
        globals_root.push_field(
            "CatBoolean",
            GffValue::List(vec![make_named_struct("K_TUTORIAL_DONE")]),
        );
        globals_root.push_field("ValBoolean", GffValue::Binary(vec![0b1000_0000]));
        let globals_gff = Gff::generic(globals_root);

        let mut archive = Erf::new(ErfFileType::Mod);
        let gff_type = ResourceTypeCode::from(ResourceType::Gff);
        archive.push_resource_with_type(
            "inventory",
            gff_type,
            write_gff_to_vec(&make_fixture_inventory_gff())
                .expect("inventory gff serialization should succeed"),
        );
        archive.push_resource_with_type("availnpc0", gff_type, b"npc".to_vec());

        let savegame_bytes =
            write_save_archive_to_vec(&archive).expect("save archive serialization");
        fs::write(save_dir.join("SAVEGAME.sav"), savegame_bytes).map_err(|source| {
            SaveEditorError::Io {
                path: save_dir.join("SAVEGAME.sav"),
                source,
            }
        })?;
        fs::write(
            save_dir.join("savenfo.res"),
            write_gff_to_vec(&nfo_gff).expect("nfo gff serialization should succeed"),
        )
        .map_err(|source| SaveEditorError::Io {
            path: save_dir.join("savenfo.res"),
            source,
        })?;
        fs::write(
            save_dir.join("PARTYTABLE.res"),
            write_gff_to_vec(&party_gff).expect("party gff serialization should succeed"),
        )
        .map_err(|source| SaveEditorError::Io {
            path: save_dir.join("PARTYTABLE.res"),
            source,
        })?;
        fs::write(
            save_dir.join("GLOBALVARS.res"),
            write_gff_to_vec(&globals_gff).expect("globals gff serialization should succeed"),
        )
        .map_err(|source| SaveEditorError::Io {
            path: save_dir.join("GLOBALVARS.res"),
            source,
        })?;
        write_fixture_screen_tga(&save_dir)?;

        Ok(save_dir)
    }

    fn write_fixture_split_save_missing_pcname() -> Result<PathBuf, SaveEditorError> {
        let save_dir = unique_temp_path("split-save-missing-pcname");
        fs::create_dir_all(&save_dir).map_err(|source| SaveEditorError::Io {
            path: save_dir.clone(),
            source,
        })?;

        let mut nfo_root = GffStruct::new(-1);
        nfo_root.push_field("SAVEGAMENAME", GffValue::String("TestSave".to_string()));
        nfo_root.push_field("AREANAME", GffValue::String("Taris".to_string()));
        nfo_root.push_field("LASTMODULE", GffValue::String("tar_m03aa".to_string()));
        nfo_root.push_field("CHEATUSED", GffValue::UInt8(0));
        nfo_root.push_field("TIMEPLAYED", GffValue::UInt32(1000));
        let nfo_gff = Gff::generic(nfo_root);

        let mut party_root = GffStruct::new(-1);
        party_root.push_field("PT_GOLD", GffValue::UInt32(1500));
        party_root.push_field("PT_XP_POOL", GffValue::Int32(22));
        party_root.push_field("PT_CHEAT_USED", GffValue::UInt8(0));
        party_root.push_field("PT_MEMBERS", GffValue::List(vec![]));
        party_root.push_field("PT_NUM_MEMBERS", GffValue::UInt8(0));
        party_root.push_field("PT_AVAIL_NPCS", GffValue::List(vec![]));
        party_root.push_field("JNL_Entries", GffValue::List(vec![]));
        let party_gff = Gff::generic(party_root);

        let mut pc_root = GffStruct::new(-1);
        pc_root.push_field("FirstName", GffValue::String("FallbackHero".to_string()));
        let pc_gff = Gff::generic(pc_root);

        let mut archive = Erf::new(ErfFileType::Mod);
        let gff_type = ResourceTypeCode::from(ResourceType::Gff);
        archive.push_resource_with_type(
            "inventory",
            gff_type,
            write_gff_to_vec(&make_fixture_inventory_gff())
                .expect("inventory gff serialization should succeed"),
        );
        archive.push_resource_with_type(
            "pc",
            ResourceTypeCode::from(ResourceType::Utc),
            write_gff_to_vec(&pc_gff).expect("pc gff serialization should succeed"),
        );

        let mut globals_root = GffStruct::new(-1);
        globals_root.push_field("CatNumber", GffValue::List(vec![]));
        globals_root.push_field("ValNumber", GffValue::Binary(vec![]));
        globals_root.push_field("CatBoolean", GffValue::List(vec![]));
        globals_root.push_field("ValBoolean", GffValue::Binary(vec![]));
        let globals_gff = Gff::generic(globals_root);

        let savegame_bytes =
            write_save_archive_to_vec(&archive).expect("save archive serialization");
        fs::write(save_dir.join("SAVEGAME.sav"), savegame_bytes).map_err(|source| {
            SaveEditorError::Io {
                path: save_dir.join("SAVEGAME.sav"),
                source,
            }
        })?;
        fs::write(
            save_dir.join("savenfo.res"),
            write_gff_to_vec(&nfo_gff).expect("nfo gff serialization should succeed"),
        )
        .map_err(|source| SaveEditorError::Io {
            path: save_dir.join("savenfo.res"),
            source,
        })?;
        fs::write(
            save_dir.join("PARTYTABLE.res"),
            write_gff_to_vec(&party_gff).expect("party gff serialization should succeed"),
        )
        .map_err(|source| SaveEditorError::Io {
            path: save_dir.join("PARTYTABLE.res"),
            source,
        })?;
        fs::write(
            save_dir.join("globalvars.res"),
            write_gff_to_vec(&globals_gff).expect("globals gff serialization should succeed"),
        )
        .map_err(|source| SaveEditorError::Io {
            path: save_dir.join("globalvars.res"),
            source,
        })?;
        write_fixture_screen_tga(&save_dir)?;

        Ok(save_dir)
    }

    fn write_fixture_screen_tga(save_dir: &Path) -> Result<(), SaveEditorError> {
        let tga = Tga::new_rgba(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        )
        .expect("tga should construct");
        let bytes = write_tga_to_vec(&tga).expect("tga should serialize");
        fs::write(save_dir.join("Screen.tga"), bytes).map_err(|source| SaveEditorError::Io {
            path: save_dir.join("Screen.tga"),
            source,
        })?;
        Ok(())
    }

    fn make_fixture_inventory_gff() -> Gff {
        Gff::generic(GffStruct::with_fields(
            -1,
            vec![gff_field("ItemList", GffValue::List(vec![]))],
        ))
    }

    fn unique_temp_path(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after unix epoch")
            .as_nanos();
        let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
        env::temp_dir().join(format!(
            "kotor-saveeditor-{}-{}-{}-{name}",
            std::process::id(),
            nanos,
            sequence
        ))
    }

    fn cleanup_file(path: &Path) {
        let _ = fs::remove_file(path);
        let pattern_prefix = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(parent) = path.parent() {
            let Ok(entries) = fs::read_dir(parent) else {
                return;
            };
            for entry in entries.flatten() {
                let filename = entry.file_name().to_string_lossy().into_owned();
                if filename.starts_with(&pattern_prefix) && filename.ends_with(".bak") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }

    fn cleanup_dir(path: &Path) {
        let _ = fs::remove_dir_all(path);
    }

    fn contains_case_insensitive_file(directory: &Path, filename: &str) -> bool {
        let Ok(entries) = fs::read_dir(directory) else {
            return false;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().eq_ignore_ascii_case(filename) {
                return true;
            }
        }
        false
    }

    fn find_case_insensitive_file(directory: &Path, filename: &str) -> PathBuf {
        let entries = fs::read_dir(directory).expect("directory should be readable");
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name.eq_ignore_ascii_case(filename) {
                return path;
            }
        }
        panic!("file `{filename}` not found in `{}`", directory.display());
    }
}
