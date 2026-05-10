//! 2DA inspection subcommands.

pub mod cell;
pub mod dump;

use clap::Subcommand;

// TODO: add `twoda diff` for comparing override vs vanilla 2DA
// tables (mod-conflict investigation).

/// Available 2DA inspection subcommands.
#[derive(Subcommand)]
pub enum TwodaCommand {
    /// Read a named 2DA from a game install and print every row as
    /// tab-separated values.
    Dump {
        /// Bare 2DA table name without the `.2da` extension
        /// (e.g. `itempropdef`, `baseitems`, `iprp_abilities`).
        table_name: String,
    },
    /// Look up a single cell in a named 2DA by row index and column
    /// name. Prints just the cell value.
    Cell {
        /// Bare 2DA table name without the `.2da` extension.
        table_name: String,
        /// Row index (0-based).
        row: usize,
        /// Column header name (case-sensitive, matches the engine
        /// API).
        column: String,
    },
}
