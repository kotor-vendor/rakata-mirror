//! ASCII string utilities shared across KotOR crates.

use std::cmp::Ordering;

/// Byte-by-byte ASCII case-insensitive ordering, zero-allocation.
///
/// Compares two strings by mapping each byte through `to_ascii_lowercase()`
/// using iterator adapters. For ASCII-only content (resource names, filenames)
/// this is equivalent to `a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase())`
/// without the per-call `String` allocation.
pub fn cmp_ascii_case_insensitive(a: &str, b: &str) -> Ordering {
    a.bytes()
        .map(|b| b.to_ascii_lowercase())
        .cmp(b.bytes().map(|b| b.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_strings() {
        assert_eq!(
            cmp_ascii_case_insensitive("hello", "hello"),
            Ordering::Equal
        );
    }

    #[test]
    fn case_insensitive_equal() {
        assert_eq!(
            cmp_ascii_case_insensitive("Hello", "hELLO"),
            Ordering::Equal
        );
    }

    #[test]
    fn ordering_preserved() {
        assert_eq!(cmp_ascii_case_insensitive("abc", "def"), Ordering::Less);
        assert_eq!(cmp_ascii_case_insensitive("DEF", "abc"), Ordering::Greater);
    }

    #[test]
    fn prefix_shorter_is_less() {
        assert_eq!(cmp_ascii_case_insensitive("ab", "abc"), Ordering::Less);
    }
}
