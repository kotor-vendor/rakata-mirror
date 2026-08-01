//! `save` subcommand group: inspect a save game against an install.
//!
//! Exercises the save tier of [`GameVfs`](rakata_extract::GameVfs)
//! (`mount_save`, the tier-0 resolution walk, `enumeration_exclusions`)
//! end-to-end against a real save and a real install, which is the only
//! setting where the shadowing behaviour is observable.

use clap::Subcommand;

pub mod gffs;
pub mod inspect;
pub mod survey;

/// `vanilla-inspector save ...` subcommands.
#[derive(Subcommand)]
pub enum SaveCommand {
    /// Rank every GIT reader fallback by how often it fires, measured
    /// against a directory of saves and the install's static GITs in
    /// one pass.
    Survey {
        /// Directory holding save folders, each with a `SAVEGAME.sav`.
        #[arg(long)]
        saves: std::path::PathBuf,
    },
    /// Mount a save and report where each of its resources resolves
    /// from, showing what the save shadows and what falls through to
    /// the install.
    Inspect {
        /// Path to the save's `SAVEGAME.sav`.
        #[arg(long)]
        save: std::path::PathBuf,
        /// Module to load before resolving. Defaults to the first
        /// module the save holds state for.
        #[arg(long)]
        module: Option<String>,
    },
}
