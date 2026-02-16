//! Save read/open entrypoints.
//!
//! This module resolves either embedded (`.sav`) or split-save directory layouts
//! into a typed [`OpenedSave`] model.

use std::fs;
use std::path::{Path, PathBuf};

use kotor_formats::{read_gff_from_bytes, read_save_archive_from_bytes};

use crate::model::SaveEditorModel;

use super::map_gff::{
    find_file_case_insensitive, find_resource_index_opt, parse_characters, parse_doors,
    parse_globals, parse_inventory, parse_nfo, parse_partytable, read_gff_file,
    read_screenshot_from_archive, read_screenshot_from_directory,
};
use super::{OpenedSave, SaveEditorError, SaveLayout};

/// Open a K1 save from `.sav`, `savegame.sav`, or split save directory.
pub fn open_save(input_path: &Path) -> Result<OpenedSave, SaveEditorError> {
    if input_path.is_dir() {
        return open_save_directory_layout(input_path, input_path.to_path_buf());
    }

    if let Some(filename) = input_path.file_name().and_then(|name| name.to_str()) {
        if filename.eq_ignore_ascii_case("savegame.sav")
            || filename.eq_ignore_ascii_case("savenfo.res")
            || filename.eq_ignore_ascii_case("globalvars.res")
            || filename.eq_ignore_ascii_case("partytable.res")
        {
            let save_dir = input_path.parent().ok_or(SaveEditorError::NoParent {
                path: input_path.to_path_buf(),
            })?;
            return open_save_directory_layout(save_dir, input_path.to_path_buf());
        }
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
