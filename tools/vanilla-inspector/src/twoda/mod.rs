//! 2DA inspection subcommands.

pub mod cell;
pub mod dump;

use clap::Subcommand;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::GameVfs;
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa};

// TODO: add `twoda diff` for comparing override vs vanilla 2DA
// tables (mod-conflict investigation).

/// Available 2DA inspection subcommands.
#[derive(Subcommand)]
pub enum TwodaCommand {
    /// Read a named 2DA from a game install and print every row as
    /// a column-aligned table.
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

/// Resolve and parse the named 2DA from the given game installation,
/// or print an error to stderr and exit with code 1.
///
/// `table_name` is canonicalized to lowercase before the resolver
/// lookup. Logs `Found ... in <source>` to stderr on success so
/// callers can pipe stdout cleanly.
pub fn load_2da(game: &GameVfs, table_name: &str) -> TwoDa {
    let normalized = table_name.to_lowercase();
    let resref = match ResRef::new(&normalized) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("2DA name `{normalized}` is not a valid resref: {e}");
            std::process::exit(1);
        }
    };
    let bytes = match game.resolve(&resref, ResourceTypeCode::from(ResourceType::TwoDa)) {
        Some(result) => {
            eprintln!(
                "Found `{normalized}.2da` via {:?} ({} bytes)",
                result.provenance,
                result.data.len()
            );
            result.data
        }
        None => {
            eprintln!("2DA `{normalized}` not found in any tier");
            std::process::exit(1);
        }
    };

    match read_twoda_from_bytes(&bytes) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Failed to parse 2DA bytes: {e}");
            std::process::exit(1);
        }
    }
}
