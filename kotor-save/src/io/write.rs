//! Save write/backup entrypoints.
//!
//! This module persists model edits back into either embedded or split-save
//! layouts and creates a backup before overwrite.

use std::fs;
use std::path::{Path, PathBuf};

use kotor_formats::{read_gff_from_bytes, write_gff_to_vec, write_save_archive_to_vec};

use crate::model::SaveEditorModel;

use super::archive_updates::apply_archive_updates;
use super::map_gff::{
    backup_directory_files, make_backup_dir, make_backup_path, read_gff_file,
    read_screenshot_from_directory, write_globals, write_nfo, write_partytable,
};
use super::{OpenedSave, SaveEditorError, SaveLayout};

/// Save the edited model in place and create a backup.
pub fn save_in_place_with_backup(opened: &mut OpenedSave) -> Result<PathBuf, SaveEditorError> {
    // K1 runtime writes `savenfo.CHEATUSED` from party-table cheat state.
    synchronize_canonical_fields(&mut opened.model);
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

fn synchronize_canonical_fields(model: &mut SaveEditorModel) {
    model.nfo.cheat_used = model.party.cheat_used;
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
