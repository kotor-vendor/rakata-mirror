//! Save write/backup entrypoints.
//!
//! This module persists model edits back into canonical split-save layouts and
//! creates a backup before overwrite.

use std::fs;
use std::path::PathBuf;

use rakata_formats::{write_gff_to_vec, write_save_archive_to_vec};

use crate::model::SaveEditorModel;

use super::archive_updates::apply_archive_updates;
use super::map_gff::{
    backup_directory_files, make_backup_dir, read_gff_file, read_screenshot_from_directory,
    write_globals, write_nfo, write_partytable,
};
use super::{OpenedSave, SaveEditorError, SaveLayout};

/// Save the edited model in place and create a backup.
pub fn save_in_place_with_backup(opened: &mut OpenedSave) -> Result<PathBuf, SaveEditorError> {
    // K1 runtime writes `savenfo.CHEATUSED` from party-table cheat state.
    synchronize_canonical_fields(&mut opened.model);
    let layout = opened.layout.clone();
    save_directory_layout(opened, &layout)
}

fn synchronize_canonical_fields(model: &mut SaveEditorModel) {
    model.nfo.cheat_used = model.party.cheat_used;
}

fn save_directory_layout(
    opened: &mut OpenedSave,
    layout: &SaveLayout,
) -> Result<PathBuf, SaveEditorError> {
    let mut savenfo_gff = read_gff_file(&layout.savenfo_path, "savenfo")?;
    let mut globals_gff = read_gff_file(&layout.globalvars_path, "globalvars")?;
    let mut partytable_gff = read_gff_file(&layout.partytable_path, "partytable")?;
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

    let backup_dir = make_backup_dir(&layout.save_dir);
    fs::create_dir_all(&backup_dir).map_err(|source| SaveEditorError::Io {
        path: backup_dir.clone(),
        source,
    })?;
    backup_directory_files(&layout.save_dir, &backup_dir)?;

    fs::write(&layout.savenfo_path, savenfo_bytes).map_err(|source| SaveEditorError::Io {
        path: layout.savenfo_path.to_path_buf(),
        source,
    })?;
    fs::write(&layout.globalvars_path, globalvars_bytes).map_err(|source| SaveEditorError::Io {
        path: layout.globalvars_path.to_path_buf(),
        source,
    })?;
    fs::write(&layout.partytable_path, partytable_bytes).map_err(|source| SaveEditorError::Io {
        path: layout.partytable_path.to_path_buf(),
        source,
    })?;

    apply_archive_updates(opened)?;
    let archive_bytes = write_save_archive_to_vec(&opened.archive)?;
    fs::write(&layout.savegame_path, &archive_bytes).map_err(|source| SaveEditorError::Io {
        path: layout.savegame_path.to_path_buf(),
        source,
    })?;
    opened.screenshot = read_screenshot_from_directory(&layout.save_dir);

    Ok(backup_dir)
}
