//! An in-memory [`ContentSource`] for decode tests.
//!
//! Resolution only ever asks for a table by name, so a decode test does
//! not need a resource tree behind it. Handing in a map of tables keeps
//! these tests off the mounting layer entirely, which is what lets this
//! crate stay clear of `rakata-extract` in every section of its
//! manifest.

use std::collections::HashMap;

use rakata_formats::content_source::ContentSource;
use rakata_formats::twoda::TwoDa;

/// Tables keyed by bare name, no extension.
#[derive(Debug, Default)]
pub(crate) struct TestTables(HashMap<String, TwoDa>);

impl TestTables {
    /// Creates a source that knows about no tables at all, which is
    /// the unresolved case every decoder has to degrade into.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Registers one table under a bare name.
    pub(crate) fn insert(&mut self, name: &str, table: &TwoDa) {
        self.0.insert(name.to_string(), table.clone());
    }

    /// Creates a source holding exactly one table.
    pub(crate) fn with(name: &str, table: &TwoDa) -> Self {
        let mut tables = Self::new();
        tables.insert(name, table);
        tables
    }
}

impl ContentSource for TestTables {
    fn twoda(&mut self, name: impl AsRef<str>) -> Option<&TwoDa> {
        self.0.get(name.as_ref())
    }
}
