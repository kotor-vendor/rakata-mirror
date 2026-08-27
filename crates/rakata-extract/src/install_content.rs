//! Install-backed [`ContentSource`](rakata_formats::content_source::ContentSource).
//!
//! Against a real install, the references a reader resolves land in three
//! different places: 2DA rows come out of the
//! resource tree, display text out of `dialog.tlk`, and an existence check
//! walks the tiers. [`InstallContent`] is the one type that answers all
//! three, so a caller hands over a single source rather than one argument
//! per capability.
//!
//! Construction is cheap and cannot fail. The talk table is read on the
//! first text lookup and not before, so a caller that only ever asks for
//! tables never pays for it, which is what `&mut self` on the trait is for.

use std::collections::HashMap;
use std::path::Path;

use rakata_core::fs::find_case_insensitive_file;
use rakata_core::{ResRef, ResourceTypeCode, StrRef};
use rakata_formats::content_source::ContentSource;
use rakata_formats::twoda::TwoDa;
use rakata_formats::{read_gff_from_bytes, GffValue};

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
    /// Names already resolved, including the ones that resolved to nothing.
    ///
    /// The override tier holds paths and reads on resolve, so asking for the
    /// same name twice is a file read rather than a memory hit. A UI drawing a
    /// list of items asks per row, so without this a scroll is a read per
    /// visible row per frame.
    ///
    /// The resolved string is cached rather than the bytes it came from. It is
    /// a fraction of the size, and it is what the caller wanted: keeping the
    /// blueprint would mean parsing it again on every hit.
    ///
    /// A miss is cached too. "This install has no such item" costs the same
    /// walk to work out as a hit, and it is the answer a modded save asks for
    /// most.
    names: HashMap<(ResRef, ResourceTypeCode, String), Option<String>>,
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
            names: HashMap::new(),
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

    /// Resolves the resource, reads the label out of it, and turns the
    /// `StrRef` into text.
    ///
    /// A localized string carries both a talk-table reference and any
    /// substrings embedded in the file itself. The reference is preferred and
    /// the substrings are the fallback, which is the order the engine reads
    /// them in: a blueprint whose `StrRef` is the invalid sentinel is saying
    /// its text is in the file rather than in the table.
    ///
    /// Reads the tree rather than a typed view, so this crate stays ignorant
    /// of what a `UTI` is. The label is the caller's for the same reason.
    fn localized(
        &mut self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
        label: &str,
    ) -> Option<String> {
        let key = (*resref, resource_type, label.to_owned());
        if let Some(known) = self.names.get(&key) {
            return known.clone();
        }
        let resolved = self.read_localized(resref, resource_type, label);
        self.names.insert(key, resolved.clone());
        resolved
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

impl InstallContent<'_> {
    /// Resolves one name, reading whatever it takes.
    ///
    /// Split from the cached entry point so the caching is one place and this
    /// stays the plain description of where a name comes from.
    fn read_localized(
        &mut self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
        label: &str,
    ) -> Option<String> {
        // Copied out before anything else, because reading the text below
        // takes the talk table mutably and the resolved bytes borrow the VFS.
        let bytes = self
            .vfs
            .resolve(resref, resource_type)?
            .data
            .clone()
            .into_owned();
        let gff = read_gff_from_bytes(&bytes).ok()?;
        let GffValue::LocalizedString(name) = gff.root.field(label)? else {
            return None;
        };
        let embedded = name
            .substrings
            .first()
            .map(|substring| substring.text.clone());
        if name.string_ref == StrRef::invalid() {
            return embedded;
        }
        self.text(name.string_ref).or(embedded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_vfs::OverrideSource;
    use rakata_core::{LanguageId, ResourceType};
    use rakata_formats::content_source::NoSource;
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDaRow};
    use rakata_formats::{
        gff_label, write_gff_to_vec, write_key_to_vec, write_tlk_to_vec, Gff, GffLocalizedString,
        GffLocalizedSubstring, GffStruct, Key, Tlk, TlkEntry,
    };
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

    /// A name resolved once is not read again.
    ///
    /// Proved by taking the file away between the two calls. The override tier
    /// reads on resolve now, so an uncached second lookup would go to a file
    /// that is no longer there and answer `None`.
    ///
    /// This matters because the tier stopped holding bytes: a list drawing one
    /// row per item asks for a name per row, and without the cache that is a
    /// read per row per frame.
    #[test]
    fn a_name_is_read_once_and_remembered() {
        let temp = TempDir::new().expect("tempdir");
        let override_dir = temp.path().join("Override");
        fs::create_dir_all(&override_dir).expect("create");

        // A blueprint whose name is embedded rather than in the talk table, so
        // the fixture needs no `dialog.tlk`.
        let mut root = GffStruct::new(-1);
        root.push_field(
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: StrRef::invalid(),
                substrings: vec![GffLocalizedSubstring {
                    string_id: 0,
                    text: "Test Blade".to_owned(),
                }],
            }),
        );
        let bytes = write_gff_to_vec(&Gff {
            file_type: *b"UTI ",
            root,
        })
        .expect("the fixture encodes");
        let file = override_dir.join("g_w_test001.uti");
        fs::write(&file, bytes).expect("write");

        let mut vfs = GameVfs::new();
        vfs.push_override(
            OverrideSource::load_from_directory(&override_dir).expect("the directory indexes"),
        );
        let mut content = InstallContent::new(&vfs);
        let resref = ResRef::new("g_w_test001").expect("a resref");
        let uti = ResourceTypeCode::from(ResourceType::Uti);

        assert_eq!(
            content.localized(&resref, uti, "LocalizedName"),
            Some("Test Blade".to_owned())
        );

        fs::remove_file(&file).expect("remove");
        assert_eq!(
            content.localized(&resref, uti, "LocalizedName"),
            Some("Test Blade".to_owned()),
            "the name was read from the file a second time rather than remembered"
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

    /// A blueprint carrying a localized field, put in the override tier.
    fn blueprint_with(label: &str, name: GffLocalizedString) -> OverrideSource {
        let mut root = GffStruct::new(-1);
        root.push_field(
            rakata_formats::gff::GffLabel::new(label).expect("a label that fits"),
            GffValue::LocalizedString(name),
        );
        let bytes = rakata_formats::write_gff_to_vec(&rakata_formats::Gff {
            file_type: *b"UTI ",
            root,
        })
        .expect("write the blueprint");

        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "g_w_blstrpstl01",
                ResourceTypeCode::from(ResourceType::Uti),
                bytes,
                "test",
            )
            .expect("add override entry");
        overrides
    }

    fn mounted(overrides: OverrideSource, root: &TempDir) -> GameVfs {
        GameVfs::from_game_root(root.path())
            .expect("mount the fixture root")
            .with_override(overrides)
    }

    /// A name in the talk table is reached through the blueprint that
    /// references it, which is the composition no other method makes.
    #[test]
    fn a_resources_name_is_read_through_its_blueprint() {
        let temp = root_with_talk_table();
        let vfs = mounted(
            blueprint_with(
                "LocalizedName",
                GffLocalizedString::new(StrRef::from_raw(0)),
            ),
            &temp,
        );
        let mut content = InstallContent::new(&vfs);
        let resref = ResRef::new("g_w_blstrpstl01").expect("valid resref");

        assert_eq!(
            content
                .localized(&resref, ResourceType::Uti.into(), "LocalizedName")
                .as_deref(),
            Some("Bastila Shan"),
            "the talk table was not reached through the blueprint"
        );

        // A label the blueprint does not carry is not an error and not a
        // guess: the caller shows the raw resref.
        assert!(content
            .localized(&resref, ResourceType::Uti.into(), "LocName")
            .is_none());

        // Neither is a resource nothing has.
        let absent = ResRef::new("nothing_has_this").expect("valid resref");
        assert!(content
            .localized(&absent, ResourceType::Uti.into(), "LocalizedName")
            .is_none());
    }

    /// A blueprint whose reference is the invalid sentinel is saying its text
    /// is in the file, so the embedded substring is what shows.
    ///
    /// Preferring the table unconditionally would render such a blueprint as
    /// unnamed while its name sat in the bytes that were just read.
    #[test]
    fn a_blueprint_carrying_its_own_text_is_read_from_the_file() {
        let temp = root_with_talk_table();
        let mut embedded = GffLocalizedString::new(StrRef::invalid());
        embedded.substrings.push(GffLocalizedSubstring {
            string_id: 0,
            text: "A Modded Blaster".to_owned(),
        });
        let vfs = mounted(blueprint_with("LocalizedName", embedded), &temp);
        let mut content = InstallContent::new(&vfs);

        assert_eq!(
            content
                .localized(
                    &ResRef::new("g_w_blstrpstl01").expect("valid resref"),
                    ResourceType::Uti.into(),
                    "LocalizedName"
                )
                .as_deref(),
            Some("A Modded Blaster")
        );
    }

    /// With no installation there is nothing to look in, and the non-answer is
    /// the same one every other method gives.
    #[test]
    fn no_source_names_nothing() {
        let mut nothing = NoSource;
        assert!(nothing
            .localized(
                &ResRef::new("g_w_blstrpstl01").expect("valid resref"),
                ResourceType::Uti.into(),
                "LocalizedName"
            )
            .is_none());
    }
}
