//! Shared vocabulary for the lazy archive indexes.
//!
//! ERF, RIM, and BIF indexes all face the same question: what should happen
//! when an archive is damaged? The answer is graded by how much of the file
//! is still trustworthy.
//!
//! - **The table will not parse.** Nothing about the archive is knowable, so
//!   indexing fails outright. Whatever is mounting it records that and moves
//!   on to the other sources it has.
//! - **The table parses but an entry points outside the file.** Everything
//!   else in the archive is still readable, so the index keeps going and
//!   marks that one entry with an [`EntryDefect`](crate::archive::EntryDefect). Reading it returns the
//!   error; reading its neighbours works.
//! - **A read fails at read time.** Already covered by the per-read
//!   `Result`.
//!
//! The middle case is why this module exists. Tools that inspect installs and
//! salvage damaged saves are most useful precisely when the data is broken,
//! so refusing to open an archive over one bad entry disables them exactly
//! when they are needed. Serving the healthy remainder is only safe because
//! the defect is recorded rather than swallowed: a caller that wants
//! strictness checks the defects and refuses on its own terms.

use std::fmt::{Display, Formatter};

/// Why an indexed entry cannot be read.
///
/// Attached to an entry at index time. The entry keeps its identity and its
/// declared byte range, so a caller can still report what the archive
/// *claimed* about the resource even though the bytes are unreachable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryDefect {
    /// The declared byte range extends past the end of the archive.
    OutOfBounds {
        /// Byte offset the entry table declared.
        offset: u64,
        /// Byte length the entry table declared.
        size: u64,
        /// Length of the archive the entry lives in.
        archive_len: u64,
    },
}

impl Display for EntryDefect {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfBounds {
                offset,
                size,
                archive_len,
            } => write!(
                formatter,
                "declared byte range {offset}..{} extends past the archive end ({archive_len})",
                offset.saturating_add(*size)
            ),
        }
    }
}

impl EntryDefect {
    /// Returns a defect when `offset..offset + size` escapes `archive_len`.
    ///
    /// Overflowing the addition counts as escaping: no real entry can span
    /// past `u64::MAX`.
    pub(crate) fn check_bounds(offset: u64, size: u64, archive_len: u64) -> Option<Self> {
        match offset.checked_add(size) {
            Some(end) if end <= archive_len => None,
            _ => Some(Self::OutOfBounds {
                offset,
                size,
                archive_len,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_inside_the_archive_is_not_a_defect() {
        assert!(EntryDefect::check_bounds(10, 20, 100).is_none());
        assert!(EntryDefect::check_bounds(0, 100, 100).is_none());
        assert!(EntryDefect::check_bounds(100, 0, 100).is_none());
    }

    #[test]
    fn a_range_past_the_end_is_a_defect() {
        let defect = EntryDefect::check_bounds(90, 20, 100).expect("range escapes");

        assert_eq!(
            defect,
            EntryDefect::OutOfBounds {
                offset: 90,
                size: 20,
                archive_len: 100
            }
        );
    }

    #[test]
    fn an_overflowing_range_is_a_defect_rather_than_a_wrap() {
        assert!(EntryDefect::check_bounds(u64::MAX, 1, u64::MAX).is_some());
    }

    #[test]
    fn the_message_names_the_range_and_the_limit() {
        let message = EntryDefect::check_bounds(90, 20, 100)
            .expect("range escapes")
            .to_string();

        assert!(message.contains("90..110"), "{message}");
        assert!(message.contains("100"), "{message}");
    }
}
