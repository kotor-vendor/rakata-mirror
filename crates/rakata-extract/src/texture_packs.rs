//! The install's `TexturePacks/` archives, mounted lazily.
//!
//! Four ERFs sit under `TexturePacks/` and no tier reached them, so every
//! texture lookup answered `None`. That is the same answer an absent resource
//! gives, which made the gap read as a finding: a census walked zero TPCs, and
//! creatures were reported as carrying no texture while declaring one.
//!
//! # Which archive is live
//!
//! `texpacks.2da` maps the player's "Texture Quality" setting to two archive
//! names, and this reads that table rather than repeating it, so a mod that
//! ships its own `texpacks.2da` is followed.
//!
//! The `gui` column names the same archive in every row, so the interface pack
//! is unconditional. The `texture` column differs per row, and exactly one of
//! those is live: the engine unloads the mounted archive before loading the
//! next, so a resref missing from the active pack is not found rather than
//! looked for elsewhere. Mounting all three would report textures the engine
//! would never load.
//!
//! # The three world packs hold the same resrefs
//!
//! Measured across the vanilla install's `swpc_tex_tpa`, `tpb` and `tpc`: 3,294
//! entries each, and the three sets are identical with nothing in any one that
//! is not in the others. So the quality setting decides the bytes and not what
//! exists, and an existence question is answerable whichever pack is mounted.
//! The claim was in `docs/src/formats/textures/tpc.md` and had not been checked
//! until this landed.

use std::path::{Path, PathBuf};

use rakata_core::fs::find_case_insensitive_directory;
use rakata_core::{ResRef, ResourceTypeCode};
use rakata_formats::erf::{ErfBinaryError, ErfIndex};

/// The 2DA the engine reads the archive names out of.
const TEXPACKS_TABLE: &str = "texpacks";

/// The row a mount takes when the caller names none.
///
/// The highest-quality row in the shipped table, which is what
/// `swkotor.ini`'s `Texture Quality` holds on a default install. A tool
/// reading textures wants the full-resolution set, and since all three world
/// packs carry the same resrefs the choice cannot change which lookups
/// succeed.
pub const DEFAULT_QUALITY_ROW: usize = 2;

/// Which of the two texture archives a hit came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TexturePackSlot {
    /// The interface pack, mounted whatever the quality setting says.
    Gui,
    /// The one world pack the quality row selects.
    World,
}

/// An archive that holds the resref, and what reading it gave.
///
/// `bytes` is a `Result` rather than the resolve answering `None` on a read
/// failure, because those are the two outcomes this whole tier exists to keep
/// apart: nothing holds the resource, against something holds it and the
/// bytes did not come back.
#[derive(Debug)]
pub struct TexturePackHit<'a> {
    /// Which of the two archives answered.
    pub slot: TexturePackSlot,
    /// The archive itself, for its name and path.
    pub pack: &'a MountedPack,
    /// The resource's bytes, or why they could not be read.
    pub bytes: Result<Vec<u8>, ErfBinaryError>,
}

/// One mounted archive, with the name it was mounted under.
#[derive(Debug)]
pub struct MountedPack {
    /// The archive's resref name, as `texpacks.2da` spells it.
    pub name: String,
    /// Where it was opened from.
    pub path: PathBuf,
    index: ErfIndex,
}

impl MountedPack {
    /// The entry table, without reading any resource bytes.
    #[must_use]
    pub fn entries(&self) -> &[rakata_formats::erf::ErfIndexEntry] {
        self.index.entries()
    }

    /// Reads one entry by its position in the table.
    ///
    /// # Errors
    ///
    /// [`ErfBinaryError`] when `index` is past the end of the table, or when
    /// the entry is listed and its payload will not read off disk.
    pub fn read_entry(&self, index: usize) -> Result<Vec<u8>, ErfBinaryError> {
        self.index.read_entry(index)
    }

    /// Reads one resource, or `None` when this archive does not hold it.
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<Result<Vec<u8>, ErfBinaryError>> {
        let position = self.index.position(resref, resource_type)?;
        Some(self.index.read_entry(position))
    }
}

/// The texture archives an install has mounted.
///
/// Empty when the install has no `TexturePacks/` directory, which a stripped
/// or partial copy will not.
#[derive(Debug, Default)]
pub struct TexturePacks {
    /// The interface pack, mounted whatever the quality setting says.
    pub gui: Option<MountedPack>,
    /// The one world pack the quality row selects.
    pub world: Option<MountedPack>,
}

impl TexturePacks {
    /// Mounts the packs `texpacks.2da` row `quality_row` names.
    ///
    /// The directory is matched case-insensitively: it is `TexturePacks` on a
    /// vanilla install and `texturepacks` on at least one modded copy, and
    /// that difference has already produced a wrong conclusion once.
    ///
    /// Opens through [`ErfIndex`], which reads the entry table and leaves the
    /// bytes on disk. The world pack alone is 399 MB on a default install.
    ///
    /// Returns an empty set rather than an error when the directory or the
    /// table is absent, since neither is a damaged install. An archive named
    /// by the table and unreadable is a defect and comes back in `defects`.
    pub fn mount(
        game_root: &Path,
        texpacks: Option<&rakata_formats::TwoDa>,
        quality_row: usize,
    ) -> (Self, Vec<TexturePackDefect>) {
        let mut defects = Vec::new();
        let dir = match find_case_insensitive_directory(game_root, "TexturePacks") {
            Ok(Some(dir)) => dir,
            // Absent is not a defect: a stripped copy ships no textures.
            Ok(None) => return (Self::default(), defects),
            // Present and unreadable is. Collapsing this into the line above
            // would be the same conflation this whole tier exists to fix, one
            // level down: an install whose directory cannot be listed would
            // report as an install with no textures.
            Err(error) => {
                defects.push(TexturePackDefect {
                    archive: "TexturePacks/".to_owned(),
                    reason: error.to_string(),
                });
                return (Self::default(), defects);
            }
        };
        let Some(table) = texpacks else {
            defects.push(TexturePackDefect {
                archive: TEXPACKS_TABLE.to_owned(),
                reason: "texpacks.2da did not resolve, so no archive name is known".to_owned(),
            });
            return (Self::default(), defects);
        };

        let mut open = |column: &str| -> Option<MountedPack> {
            let name = table.cell(quality_row, column)?;
            if name.is_empty() || name == "****" {
                return None;
            }
            let path = dir.join(format!("{name}.erf"));
            match ErfIndex::open(&path) {
                Ok(index) => Some(MountedPack {
                    name: name.to_owned(),
                    path,
                    index,
                }),
                Err(error) => {
                    defects.push(TexturePackDefect {
                        archive: name.to_owned(),
                        reason: error.to_string(),
                    });
                    None
                }
            }
        };

        let gui = open("gui");
        let world = open("texture");
        (Self { gui, world }, defects)
    }

    /// Reads one resource from the mounted packs.
    ///
    /// The world pack is checked before the interface pack. The two share no
    /// resref in the shipped install, so the order decides nothing there; it
    /// is fixed so a mod that puts one in both gets a stable answer.
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<TexturePackHit<'_>> {
        for (slot, pack) in self.mounted() {
            if let Some(bytes) = pack.resolve(resref, resource_type) {
                return Some(TexturePackHit { slot, pack, bytes });
            }
        }
        None
    }

    /// Every mounted archive with the slot it fills, world pack first.
    ///
    /// The slot is yielded rather than left for the caller to work out. Both
    /// call sites reconstructed it by comparing the pack's address against
    /// `self.world`, which is the iterator throwing away something it knew.
    pub fn mounted(&self) -> impl Iterator<Item = (TexturePackSlot, &MountedPack)> {
        self.world
            .iter()
            .map(|pack| (TexturePackSlot::World, pack))
            .chain(self.gui.iter().map(|pack| (TexturePackSlot::Gui, pack)))
    }

    /// Whether anything is mounted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.gui.is_none() && self.world.is_none()
    }
}

/// An archive the table named that could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexturePackDefect {
    /// The archive name from `texpacks.2da`, or the table itself.
    pub archive: String,
    /// Why it did not mount.
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_core::ResourceType;
    use rakata_formats::erf::{write_erf_to_vec, Erf, ErfResource};
    use rakata_formats::TwoDa;
    use tempfile::TempDir;

    /// A one-resource archive on disk under `dir`.
    fn write_pack(dir: &Path, name: &str, resref: &str) {
        let mut erf = Erf::new(rakata_formats::erf::ErfFileType::Erf);
        erf.resources.push(ErfResource {
            name_as_read: None,
            resref: ResRef::new(resref).expect("valid resref"),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            data: b"pixels".to_vec(),
        });
        let bytes = write_erf_to_vec(&erf).expect("writes");
        std::fs::write(dir.join(format!("{name}.erf")), bytes).expect("writes file");
    }

    /// The shipped table's shape, with one row.
    fn table(texture: &str, gui: &str) -> TwoDa {
        let mut twoda = TwoDa::new(vec![
            "desc".to_owned(),
            "texture".to_owned(),
            "gui".to_owned(),
        ]);
        twoda
            .push_row(
                "0",
                vec!["TEST".to_owned(), texture.to_owned(), gui.to_owned()],
            )
            .expect("one row");
        twoda
    }

    /// The directory is `TexturePacks` on a vanilla install and
    /// `texturepacks` on at least one modded copy, and that difference has
    /// already produced a wrong conclusion. Lowercase on disk, mixed case in
    /// the lookup.
    #[test]
    fn the_directory_name_is_matched_case_insensitively() {
        let temp = TempDir::new().expect("tempdir");
        let dir = temp.path().join("texturepacks");
        std::fs::create_dir(&dir).expect("create");
        write_pack(&dir, "world_pack", "grass");
        write_pack(&dir, "gui_pack", "button");

        let (packs, defects) =
            TexturePacks::mount(temp.path(), Some(&table("world_pack", "gui_pack")), 0);

        assert!(defects.is_empty(), "{defects:?}");
        assert_eq!(
            packs
                .mounted()
                .map(|(_, p)| p.name.as_str())
                .collect::<Vec<_>>(),
            ["world_pack", "gui_pack"],
            "a lowercase directory has to resolve"
        );
    }

    /// A row names one world pack, and only that one is mounted.
    ///
    /// The engine unloads the mounted archive before loading the next, so a
    /// resref missing from the active pack is not found rather than looked
    /// for in the other two. Mounting all three would answer for textures the
    /// engine would never load.
    #[test]
    fn only_the_row_s_world_pack_is_mounted() {
        let temp = TempDir::new().expect("tempdir");
        let dir = temp.path().join("TexturePacks");
        std::fs::create_dir(&dir).expect("create");
        write_pack(&dir, "high", "only_in_high");
        write_pack(&dir, "low", "only_in_low");
        write_pack(&dir, "gui_pack", "button");

        let (packs, _) = TexturePacks::mount(temp.path(), Some(&table("low", "gui_pack")), 0);

        let tpc = ResourceTypeCode::from(ResourceType::Tpc);
        assert!(
            packs
                .resolve(&ResRef::new("only_in_low").expect("valid"), tpc)
                .is_some(),
            "the row's own pack answers"
        );
        assert!(
            packs
                .resolve(&ResRef::new("only_in_high").expect("valid"), tpc)
                .is_none(),
            "a pack the row did not name must not answer"
        );
    }

    /// No directory is not a defect; a named archive that will not open is.
    #[test]
    fn a_missing_directory_is_quiet_and_a_missing_archive_is_not() {
        let temp = TempDir::new().expect("tempdir");
        let (packs, defects) =
            TexturePacks::mount(temp.path(), Some(&table("world_pack", "gui_pack")), 0);
        assert!(packs.is_empty());
        assert!(defects.is_empty(), "a stripped install ships no textures");

        let dir = temp.path().join("TexturePacks");
        std::fs::create_dir(&dir).expect("create");
        let (packs, defects) =
            TexturePacks::mount(temp.path(), Some(&table("world_pack", "gui_pack")), 0);
        assert!(packs.is_empty());
        assert_eq!(
            defects.len(),
            2,
            "the table named two archives and neither is there: {defects:?}"
        );
    }

    /// A row the table does not have mounts nothing rather than panicking.
    #[test]
    fn a_row_past_the_table_mounts_nothing() {
        let temp = TempDir::new().expect("tempdir");
        let dir = temp.path().join("TexturePacks");
        std::fs::create_dir(&dir).expect("create");
        write_pack(&dir, "world_pack", "grass");

        let (packs, defects) =
            TexturePacks::mount(temp.path(), Some(&table("world_pack", "gui_pack")), 99);
        assert!(packs.is_empty());
        assert!(defects.is_empty());
    }
}
