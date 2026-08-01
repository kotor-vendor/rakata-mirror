//! `survey <format> <field>`: what does vanilla actually use here?
//!
//! One home for every "walk the corpus and tally which 2DA rows it
//! references" question. Each survey decodes a typed view, walks one list
//! field, joins against the 2DA that names its rows, and reports what turns
//! up. Used to decide which ids are worth typed decoded-view variants: an id
//! no vanilla resource references does not need one.
//!
//! `--detail` reports the same walk per resource rather than aggregated,
//! which is what you want once an aggregate number looks wrong and you need
//! to know which resources produced it. It is a granularity switch on one
//! question rather than a separate question, so it is a flag rather than its
//! own verb.
//!
//! A command belongs here rather than beside `inspect` if it walks the whole
//! corpus, which is visible in whether it takes a thread count.

use clap::Subcommand;

use crate::utc::detail::ListKind;

/// Corpus field-frequency surveys, one variant per format.
#[derive(Subcommand)]
pub enum SurveyCommand {
    /// Tally which 2DA rows a UTC list field references.
    Utc {
        /// Which list field to walk.
        field: ListKind,
        /// Report per resource instead of aggregated across the corpus.
        #[arg(long)]
        detail: bool,
    },
    /// Report which unaudited absent-field defaults actually fire, split
    /// into live, latent and never-reached by either corpus.
    Absent {
        /// Directory of save folders to sweep alongside the install.
        #[arg(long)]
        saves: Option<std::path::PathBuf>,
    },
    /// Tally which 2DA rows a UTI list field references.
    Uti {
        /// Which list field to walk.
        field: UtiField,
    },
}

/// Which UTI list field to survey.
///
/// One variant today. It exists rather than being implied so that
/// `survey uti properties` reads the same way as `survey utc feats`, and so
/// a second UTI field is an addition rather than a change of shape.
#[derive(Copy, Clone, Debug, clap::ValueEnum)]
pub enum UtiField {
    /// `PropertiesList` entries, joined against `itempropdef.2da`.
    Properties,
}
