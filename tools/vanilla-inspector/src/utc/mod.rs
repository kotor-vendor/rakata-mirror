//! UTC (creature blueprint) inspection subcommands.

pub mod class_stats;
pub mod detail;
pub mod feat_stats;
pub mod special_ability_stats;

use clap::Subcommand;

/// Available UTC inspection subcommands.
// CLIPPY: every current variant is a corpus survey ("...Stats"),
// which is descriptive rather than redundant noise; a future
// non-survey subcommand (e.g. `Inspect`, `Dump`) will naturally
// clear the lint without forcing variant rename + `#[command(name)]`
// gymnastics on the existing entries.
#[allow(clippy::enum_variant_names)]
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
    /// Walk every UTC resource in the install and print a frequency
    /// table of which `spells.2da` rows the corpus's
    /// `SpecialAbilityList` entries reference. Used to prioritize
    /// which spell ids need typed `DecodedSpecialAbility` variants
    /// in the UTC decoded view.
    SpecialAbilityStats,
    /// Per-resource breakdown of a UTC list field; one line per UTC
    /// carrying any entries in the chosen list, sorted by total
    /// descending. Inverse of the `*-stats` aggregate surveys.
    Detail {
        /// Which UTC list field to break down (classes, feats,
        /// special-abilities).
        #[arg(value_enum)]
        list: detail::ListKind,
    },
}
