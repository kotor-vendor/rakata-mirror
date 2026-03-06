//! MDL/MDX model format inspection subcommands.

pub mod ascii_corpus;
pub mod compare;
pub mod corpus;
pub mod extract;
pub mod inspect;
pub mod rewrite_all;
pub mod stats;

use std::path::PathBuf;

use clap::Subcommand;

/// Available MDL inspection subcommands.
#[derive(Subcommand)]
pub enum MdlCommand {
    /// Extract an MDL+MDX pair from game archives.
    Extract {
        /// Path to game installation directory.
        game_dir: PathBuf,
        /// Resource reference name of the model.
        resref: String,
        /// Output directory (default: current directory).
        #[arg(long, default_value = ".")]
        output: PathBuf,
    },
    /// Roundtrip a single model and show byte-level diff.
    Inspect {
        /// Path to game installation directory.
        game_dir: PathBuf,
        /// Resource reference name of the model.
        resref: String,
        /// Output directory for roundtrip artifacts.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Binary roundtrip validation across the entire model corpus.
    Corpus {
        /// Path to game installation directory.
        game_dir: PathBuf,
    },
    /// ASCII roundtrip validation across the entire model corpus.
    AsciiCorpus {
        /// Path to game installation directory.
        game_dir: PathBuf,
    },
    /// Rewrite all MDL+MDX files through the reader/writer pipeline to an output directory.
    RewriteAll {
        /// Path to game installation directory.
        game_dir: PathBuf,
        /// Output directory for rewritten files.
        output: PathBuf,
    },
}
