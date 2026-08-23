//! `survey absent`: which unexamined absent-defaults actually fire.
//!
//! An entry marked `Unexamined` is a value nobody has checked. That only
//! matters where the fallback runs: a label present in every file the engine
//! ships never reaches its default, so the entry is latent and the audit can
//! close over it. The sweep walks both corpora and splits the unexamined set
//! into the two, which is the close condition for the absent-default audit
//! rather than a progress report.
//!
//! It also reports the `Unanswered` entries that fire. Those are terminal
//! states, so they do not block a close, but a fallback that runs on real
//! files whose value no page states is the danger list: we do not know what we
//! are producing and it happens often.
//!
//! Four outcomes per entry, and the last two are why this cannot be a single
//! number. A path the corpus never reached says nothing either way, and
//! reporting it as a zero firing rate would read as evidence the fallback is
//! safe. A path no typed view carries is unanswerable for a different reason
//! again: the corpus may hit it constantly, but nothing downstream can observe
//! what the engine substituted, because there is no field to observe it
//! through.

use std::path::Path;

/// Reports that the sweep has no subject on the vocabulary it was built for.
///
/// Every view now declares its schema as `rakata_formats::schema::Field`, and
/// the classifier walked the vocabulary they left, which is deleted. Printing
/// an empty table instead would
/// be the one thing this command must not do: a sweep that covered nothing and
/// a sweep that found nothing read identically as a blank table, and the
/// second is the reading a blank invites.
pub fn run(_game_dir: &Path, _saves_dir: Option<&Path>, _threads: Option<usize>) {
    println!(
        "Nothing swept. Every view now declares its schema as \
         `rakata_formats::schema::Field`, and the classifier this command \
         drove walked the vocabulary they left. It reports no coverage rather \
         than clean coverage until it is rebuilt against the new schema."
    );
}
