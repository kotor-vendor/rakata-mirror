//! UTI (item blueprint) inspection subcommands.

pub mod property_stats;

use clap::Subcommand;

/// Available UTI inspection subcommands.
#[derive(Subcommand)]
pub enum UtiCommand {
    /// Walk every UTI resource in the install, decode its
    /// `PropertiesList`, and print a frequency table of which
    /// `PropertyName` rows are actually consumed by vanilla items.
    /// Used to prioritize which `itempropdef.2da` labels need typed
    /// `DecodedProperty` variants.
    PropertyStats,
}
