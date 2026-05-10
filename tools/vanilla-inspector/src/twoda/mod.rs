//! 2DA inspection subcommands.

pub mod dump;

use std::path::PathBuf;

use clap::Subcommand;

// TODO: add `twoda diff` for comparing override vs vanilla 2DA
// tables (mod-conflict investigation).

/// Available 2DA inspection subcommands.
#[derive(Subcommand)]
pub enum TwodaCommand {
    /// Read a named 2DA from a game install and print every row as
    /// tab-separated values.
    Dump {
        /// Path to game installation directory.
        game_dir: PathBuf,
        /// Bare 2DA table name without the `.2da` extension
        /// (e.g. `itempropdef`, `baseitems`, `iprp_abilities`).
        table_name: String,
    },
}
