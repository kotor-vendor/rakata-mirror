//! UTC (creature blueprint) inspection subcommands.

pub mod class_stats;
pub mod feat_stats;

use clap::Subcommand;

/// Available UTC inspection subcommands.
#[derive(Subcommand)]
pub enum UtcCommand {
    /// Walk every UTC resource in the install and print a frequency
    /// table of which `classes.2da` rows the corpus's `ClassList`
    /// entries reference. Used to prioritize which class ids need
    /// typed `DecodedClass` variants in the UTC decoded view.
    ClassStats,
    /// Walk every UTC resource in the install and print a frequency
    /// table of which `feat.2da` rows the corpus's `FeatList`
    /// entries reference. Used to prioritize which feat ids need
    /// typed `DecodedFeat` variants in the UTC decoded view.
    FeatStats,
}
