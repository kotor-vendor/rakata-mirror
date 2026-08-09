//! Install-backed [`ContentSource`](rakata_formats::content_source::ContentSource) for the decoded views.
//!
//! A decoded view resolves external references, and against a real install
//! those references land in three different places: 2DA rows come out of the
//! resource tree, display text out of `dialog.tlk`, and an existence check
//! walks the tiers. [`InstallContent`] is the one type that answers all
//! three, so a caller hands over a single source rather than one argument
//! per capability.
//!
//! Construction is cheap and cannot fail. The talk table is read on the
//! first text lookup and not before, so a caller that only ever asks for
//! tables never pays for it, which is what `&mut self` on the trait is for.

use std::path::Path;

use rakata_core::fs::find_case_insensitive_file;
use rakata_core::{ResRef, ResourceTypeCode, StrRef};
use rakata_formats::content_source::ContentSource;
use rakata_formats::twoda::TwoDa;

use crate::game_vfs::GameVfs;
use crate::talktable::TalkTable;
use crate::twoda_cache::TwoDaCache;

/// The talk table's three states, which one `Option` cannot express.
///
/// Telling "not asked for yet" from "asked for and not there" is what stops
/// a missing `dialog.tlk` being re-read from disk on every text lookup.
enum TalkTableSlot {
    Unloaded,
    Loaded(TalkTable),
    Unavailable,
}

/// A [`ContentSource`] backed by a mounted game install.
///
/// Implements every capability: tables through a [`TwoDaCache`], text and
/// voiceover through the install's `dialog.tlk`, and existence through the
/// [`GameVfs`] tier walk.
///
/// Not `Debug`, matching [`TwoDaCache`]: the interesting state is a pile of
/// parsed tables and a talk table, and printing either is noise.
pub struct InstallContent<'a> {
    vfs: &'a GameVfs,
    tables: TwoDaCache<'a>,
    talk_table: TalkTableSlot,
}

impl<'a> InstallContent<'a> {
    /// Builds a content source over a mounted install.
    ///
    /// Reads nothing. Both the table cache and the talk table populate on
    /// first use, so constructing one for a caller that asks nothing costs
    /// a couple of pointers.
    pub fn new(vfs: &'a GameVfs) -> Self {
        Self {
            vfs,
            tables: TwoDaCache::new(vfs),
            talk_table: TalkTableSlot::Unloaded,
        }
    }

    /// Returns the VFS this source resolves against.
    pub fn vfs(&self) -> &'a GameVfs {
        self.vfs
    }

    /// Returns the talk table if one has already been read, reading nothing.
    ///
    /// `None` covers both "no text lookup has happened yet" and "the load
    /// was tried and there is no readable `dialog.tlk`", which is the right
    /// answer for a caller wanting the table itself and the reason this does
    /// not trigger the load.
    pub fn loaded_talk_table(&self) -> Option<&TalkTable> {
        match &self.talk_table {
            TalkTableSlot::Loaded(table) => Some(table),
            TalkTableSlot::Unloaded | TalkTableSlot::Unavailable => None,
        }
    }

    /// Returns the talk table, reading it from the game root on first call.
    ///
    /// A read failure is recorded as unavailable rather than surfaced: the
    /// capability returns `None` for a missing entry either way, and a
    /// caller that needs the reason opens a [`TalkTable`] itself. Recording
    /// it is what keeps a broken install from re-reading on every lookup.
    fn talk_table(&mut self) -> Option<&TalkTable> {
        if matches!(self.talk_table, TalkTableSlot::Unloaded) {
            self.talk_table = match self.vfs.game_root().and_then(dialog_tlk_path) {
                Some(path) => match TalkTable::read_from_file(path) {
                    Ok(table) => TalkTableSlot::Loaded(table),
                    Err(_) => TalkTableSlot::Unavailable,
                },
                None => TalkTableSlot::Unavailable,
            };
        }
        self.loaded_talk_table()
    }
}

/// Locates `dialog.tlk` under a game root, matching the name case-insensitively.
fn dialog_tlk_path(game_root: &Path) -> Option<std::path::PathBuf> {
    find_case_insensitive_file(game_root, "dialog.tlk")
        .ok()
        .flatten()
}

impl ContentSource for InstallContent<'_> {
    /// Discards the reason a table lookup failed. A caller that needs it
    /// holds a [`TwoDaCache`] and reaches its inherent method.
    fn twoda(&mut self, name: impl AsRef<str>) -> Option<&TwoDa> {
        self.tables.twoda(name).ok()
    }

    fn text(&mut self, strref: StrRef) -> Option<String> {
        self.talk_table()?.string(strref).map(str::to_string)
    }

    fn voiceover(&mut self, strref: StrRef) -> Option<ResRef> {
        self.talk_table()?.sound(strref).copied()
    }

    /// Answers by resolving the resource and dropping the bytes, since the
    /// tier walk has no probe that stops short of reading. Fine for the
    /// handful of references a view resolves; a caller checking thousands
    /// should expect the reads.
    fn resource_exists(
        &mut self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<bool> {
        Some(self.vfs.resolve(resref, resource_type).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_vfs::OverrideSource;
    use rakata_core::{LanguageId, ResourceType};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDaRow};
    use rakata_formats::{write_key_to_vec, write_tlk_to_vec, Key, Tlk, TlkEntry};
    use std::fs;
    use tempfile::TempDir;

    fn one_table() -> TwoDa {
        TwoDa {
            headers: vec!["label".to_string()],
            rows: vec![TwoDaRow {
                label: "0".to_string(),
                cells: vec!["alpha".to_string()],
            }],
        }
    }

    fn override_with_table(name: &str) -> OverrideSource {
        let bytes = write_twoda_to_vec(&one_table()).expect("write 2da fixture");
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                name,
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add override entry");
        overrides
    }

    /// A mountable game root. `from_game_root` insists on a `chitin.key`,
    /// so an empty one stands in for the install these tests do not need.
    fn game_root() -> TempDir {
        let temp = TempDir::new().expect("create tempdir");
        fs::write(
            temp.path().join("chitin.key"),
            write_key_to_vec(&Key::new()).expect("write key"),
        )
        .expect("write fixture");
        temp
    }

    /// A game root holding one `dialog.tlk` with a single entry.
    fn root_with_talk_table() -> TempDir {
        let mut tlk = Tlk::new(LanguageId::from_raw(0));
        tlk.entries.push(TlkEntry::new(
            "Bastila Shan",
            ResRef::new("nm03aabast").expect("valid resref"),
        ));
        let temp = game_root();
        fs::write(
            temp.path().join("dialog.tlk"),
            write_tlk_to_vec(&tlk).expect("write tlk"),
        )
        .expect("write fixture");
        temp
    }

    #[test]
    fn text_and_voiceover_come_from_the_installs_talk_table() {
        let temp = root_with_talk_table();
        let vfs = GameVfs::from_game_root(temp.path()).expect("mount the fixture root");
        let mut content = InstallContent::new(&vfs);

        assert_eq!(
            content.text(StrRef::from_raw(0)).as_deref(),
            Some("Bastila Shan")
        );
        assert_eq!(
            content.voiceover(StrRef::from_raw(0)),
            Some(ResRef::new("nm03aabast").expect("valid resref"))
        );
        assert_eq!(
            content.text(StrRef::from_raw(77)),
            None,
            "a strref past the end is a miss, not a panic"
        );
    }

    #[test]
    fn asking_only_for_tables_never_reads_the_talk_table() {
        // The load is deferred so a caller that never wants text does not pay
        // for a file that runs to megabytes on a real install.
        let temp = root_with_talk_table();
        let vfs = GameVfs::from_game_root(temp.path())
            .expect("mount the fixture root")
            .with_override(override_with_table("appearance"));
        let mut content = InstallContent::new(&vfs);

        assert!(content.twoda("appearance").is_some(), "the table resolves");
        assert!(
            content.loaded_talk_table().is_none(),
            "a 2DA lookup must not drag the talk table in"
        );

        content.text(StrRef::from_raw(0));
        assert!(
            content.loaded_talk_table().is_some(),
            "the first text lookup is what loads it"
        );
    }

    #[test]
    fn a_root_with_no_talk_table_answers_none_without_retrying() {
        let temp = game_root();
        let vfs = GameVfs::from_game_root(temp.path()).expect("mount the fixture root");
        let mut content = InstallContent::new(&vfs);

        assert_eq!(content.text(StrRef::from_raw(0)), None);
        assert_eq!(content.voiceover(StrRef::from_raw(0)), None);
        assert!(
            matches!(content.talk_table, TalkTableSlot::Unavailable),
            "the failed load is recorded so the next lookup does not hit the disk again"
        );
    }

    #[test]
    fn existence_tells_a_hit_from_a_looked_and_absent() {
        // The whole reason the capability returns an optional bool: this
        // source can look, so it is entitled to say `false`. A source that
        // cannot look answers `None`, which the trait's default covers.
        let vfs = GameVfs::new().with_override(override_with_table("appearance"));
        let mut content = InstallContent::new(&vfs);
        let twoda = ResourceTypeCode::from(ResourceType::TwoDa);

        assert_eq!(
            content.resource_exists(&ResRef::new("appearance").expect("valid"), twoda),
            Some(true)
        );
        assert_eq!(
            content.resource_exists(&ResRef::new("racialtypes").expect("valid"), twoda),
            Some(false)
        );
    }

    #[test]
    fn a_table_lookup_reaches_the_cache_and_folds_failure_into_none() {
        let mut overrides = override_with_table("appearance");
        overrides
            .add_entry(
                "broken",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a valid 2da file".to_vec(),
                "test",
            )
            .expect("add override entry");
        let vfs = GameVfs::new().with_override(overrides);
        let mut content = InstallContent::new(&vfs);

        assert_eq!(
            content
                .twoda("appearance")
                .and_then(|table| table.rows.first())
                .and_then(|row| row.cells.first())
                .map(String::as_str),
            Some("alpha")
        );
        // Missing, unparseable and invalid-name all collapse to None here;
        // the cache's inherent method is where the distinction survives.
        assert!(content.twoda("racialtypes").is_none());
        assert!(content.twoda("broken").is_none());
        assert!(content.twoda("café").is_none());
    }
}
