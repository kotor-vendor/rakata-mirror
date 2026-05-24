//! `modules` subcommand group: catalogue inspection of the install's
//! `modules/` directory.
//!
//! Exercises the [`GameVfs`](rakata_extract::GameVfs) catalogue API
//! (`list_modules`, `module_files`, `open_module`) end-to-end as a
//! sanity check that the surface composes the way real consumers
//! would build on top of it.

use clap::Subcommand;

pub mod list;
pub mod show;

/// `vanilla-inspector modules ...` subcommands.
#[derive(Subcommand)]
pub enum ModulesCommand {
    /// Print every module root name discoverable under
    /// `<game_root>/modules/`, one per line.
    List,
    /// Print the archive files and resource composition for a single
    /// module without mounting it.
    Show {
        /// Module root name (e.g. `danm13`, `m01aa`). Matched
        /// case-insensitively against the canonical module roots.
        name: String,
    },
}
