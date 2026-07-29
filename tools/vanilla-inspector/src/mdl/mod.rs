//! MDL/MDX model format inspection subcommands.

pub mod ascii_corpus;
pub mod compare;
pub mod corpus;
pub mod extract;
pub mod inspect;
pub mod stats;

use std::path::PathBuf;

use clap::Subcommand;

/// Available MDL inspection subcommands.
#[derive(Subcommand)]
pub enum MdlCommand {
    /// Extract an MDL+MDX pair from game archives.
    Extract {
        /// Resource reference name of the model.
        resref: String,
        /// Output directory (default: current directory).
        #[arg(long, default_value = ".")]
        output: PathBuf,
    },
    /// Roundtrip a single model and show byte-level diff.
    Inspect {
        /// Resource reference name of the model.
        resref: String,
        /// Output directory for roundtrip artifacts.
        #[arg(long)]
        output: Option<PathBuf>,
    },
}
