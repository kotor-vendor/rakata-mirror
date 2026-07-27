//! Lazy ERF-family index: tables in memory, entry bytes on demand.
//!
//! [`read_erf`](super::read_erf) buffers a whole archive and decodes every
//! resource up front, which is the wrong shape for a game install: mounting
//! a module or a save means paying for megabytes of resource data to answer
//! lookups that touch a handful of entries. [`ErfIndex`] parses the header,
//! the localized strings, and both entry tables once, then reads an entry's
//! bytes only when asked for them.
//!
//! Because the backing store is a [`SectionReader`], an index can be built
//! over a window *inside* another archive. That is what makes a save game
//! readable without unpacking it: per-module archives live at offsets inside
//! `SAVEGAME.sav`, and [`ErfIndex::entry_section`] hands back the window to
//! index one in place.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::{Arc, Mutex};

use rakata_core::{ResRef, ResourceTypeCode, StrRef};

use super::layout::{self, ErfHeader};
use super::{ErfBinaryError, ErfFileType, ErfLocalizedString, ErfReadOptions, FILE_HEADER_SIZE};
use crate::section_reader::SectionReader;

/// One indexed resource: its identity and where its bytes live.
///
/// Offsets are relative to the start of the archive, which for a nested
/// archive is the start of its window rather than the start of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErfIndexEntry {
    /// Resource name.
    pub resref: ResRef,
    /// Resource type code.
    pub resource_type: ResourceTypeCode,
    /// Byte offset of the resource data within the archive.
    pub offset: u64,
    /// Byte length of the resource data.
    pub size: u64,
}

/// A lazily-read ERF-family archive.
///
/// Holds the archive's tables and metadata; resource bytes are read from the
/// backing source on each request. Cheap to construct relative to
/// [`read_erf`](super::read_erf) on any archive whose data dwarfs its tables.
#[derive(Debug)]
pub struct ErfIndex<R = File> {
    section: SectionReader<R>,
    file_type: ErfFileType,
    build_year: u32,
    build_day: u32,
    description_strref: StrRef,
    localized_strings: Vec<ErfLocalizedString>,
    entries: Vec<ErfIndexEntry>,
    lookup: HashMap<(ResRef, ResourceTypeCode), usize>,
}

impl ErfIndex<File> {
    /// Opens an archive from disk and indexes it.
    ///
    /// Errors when the file cannot be opened or its tables do not parse.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ErfBinaryError> {
        Self::open_with_options(path, ErfReadOptions::default())
    }

    /// Opens an archive from disk with explicit read options.
    pub fn open_with_options(
        path: impl AsRef<Path>,
        options: ErfReadOptions,
    ) -> Result<Self, ErfBinaryError> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Self::new_with_options(
            SectionReader::whole(Arc::new(Mutex::new(file)), len),
            options,
        )
    }
}

impl<R: Read + Seek> ErfIndex<R> {
    /// Indexes the archive occupying `section`.
    pub fn new(section: SectionReader<R>) -> Result<Self, ErfBinaryError> {
        Self::new_with_options(section, ErfReadOptions::default())
    }

    /// Indexes the archive occupying `section` with explicit read options.
    ///
    /// Reads the header and both entry tables immediately, and validates every
    /// entry against the section bounds, so a truncated or corrupt table is
    /// rejected here rather than on a later read.
    pub fn new_with_options(
        section: SectionReader<R>,
        options: ErfReadOptions,
    ) -> Result<Self, ErfBinaryError> {
        let header_bytes = read_region(&section, 0, u64_from(FILE_HEADER_SIZE)?, "ERF header")?;
        let header = ErfHeader::parse(&header_bytes, options)?;

        let localized_strings = if header.language_count > 0 {
            let block = read_region(
                &section,
                u64_from(header.localized_strings_offset)?,
                u64_from(header.localized_string_size)?,
                "localized string block",
            )?;
            layout::parse_localized_strings(&block, header.language_count)?
        } else {
            Vec::new()
        };

        let keys_table = read_region(
            &section,
            u64_from(header.keys_offset)?,
            u64_from(header.keys_table_size()?)?,
            "keys table",
        )?;
        let resources_table = read_region(
            &section,
            u64_from(header.resources_offset)?,
            u64_from(header.resources_table_size()?)?,
            "resources table",
        )?;

        let mut entries = Vec::with_capacity(header.entry_count);
        let mut lookup = HashMap::with_capacity(header.entry_count);
        for key_index in 0..header.entry_count {
            let key = layout::parse_key_entry(&keys_table, key_index)?;
            if key.resource_id >= header.entry_count {
                return Err(ErfBinaryError::InvalidData(format!(
                    "keys[{key_index}] references missing resource id {}",
                    key.resource_id
                )));
            }
            let (data_offset, data_size) =
                layout::parse_resource_entry(&resources_table, key.resource_id)?;
            let offset = u64_from(data_offset)?;
            let size = u64_from(data_size)?;
            if offset
                .checked_add(size)
                .is_none_or(|end| end > section.len())
            {
                return Err(ErfBinaryError::InvalidHeader(format!(
                    "resource data[{key_index}] exceeds file bounds"
                )));
            }

            // First entry wins on a duplicate name, matching the eager
            // reader's first-match lookup.
            lookup
                .entry((key.resref, key.resource_type))
                .or_insert(entries.len());
            entries.push(ErfIndexEntry {
                resref: key.resref,
                resource_type: key.resource_type,
                offset,
                size,
            });
        }

        Ok(Self {
            section,
            file_type: header.file_type,
            build_year: header.build_year,
            build_day: header.build_day,
            description_strref: header.description_strref,
            localized_strings,
            entries,
            lookup,
        })
    }

    /// Reads the bytes of the resource named `resref` with `resource_type`.
    ///
    /// Returns `Ok(None)` when the archive holds no such resource, and `Err`
    /// only when a matching entry exists but its bytes cannot be read.
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Result<Option<Vec<u8>>, ErfBinaryError> {
        let Some(index) = self.lookup.get(&(*resref, resource_type)) else {
            return Ok(None);
        };
        self.read_entry(*index).map(Some)
    }

    /// Reads the bytes of the entry at `index` in table order.
    ///
    /// Errors when `index` is out of range or the read fails.
    pub fn read_entry(&self, index: usize) -> Result<Vec<u8>, ErfBinaryError> {
        let entry = self.entries.get(index).ok_or_else(|| {
            ErfBinaryError::InvalidData(format!("resource index {index} is out of range"))
        })?;
        self.entry_section(index)
            .ok_or_else(|| {
                ErfBinaryError::InvalidHeader(format!("resource data[{index}] exceeds file bounds"))
            })
            .and_then(|section| {
                section.read_all().map_err(|source| {
                    ErfBinaryError::InvalidData(format!(
                        "failed reading {} bytes for {}: {source}",
                        entry.size, entry.resref
                    ))
                })
            })
    }

    /// Returns a window over the entry's bytes without reading them.
    ///
    /// This is how a nested archive is opened in place: pass the returned
    /// window to [`ErfIndex::new`] to index an archive stored as an entry of
    /// this one. Returns `None` when `index` is out of range.
    pub fn entry_section(&self, index: usize) -> Option<SectionReader<R>> {
        let entry = self.entries.get(index)?;
        self.section.section(entry.offset, entry.size)
    }

    /// Returns a window over the named resource's bytes without reading them.
    pub fn resource_section(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<SectionReader<R>> {
        let index = *self.lookup.get(&(*resref, resource_type))?;
        self.entry_section(index)
    }

    /// Iterates every resource, pairing its entry with freshly-read bytes.
    ///
    /// Each item is read on demand, so a caller that stops early pays only
    /// for what it consumed.
    pub fn iter_resources(
        &self,
    ) -> impl Iterator<Item = Result<(&ErfIndexEntry, Vec<u8>), ErfBinaryError>> + '_ {
        self.entries
            .iter()
            .enumerate()
            .map(move |(index, entry)| self.read_entry(index).map(|bytes| (entry, bytes)))
    }
}

impl<R> ErfIndex<R> {
    /// Returns the indexed entries in table order.
    pub fn entries(&self) -> &[ErfIndexEntry] {
        &self.entries
    }

    /// Returns the number of indexed resources.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the archive holds no resources.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the archive's container signature.
    pub fn file_type(&self) -> ErfFileType {
        self.file_type
    }

    /// Returns the archive's build year field.
    pub fn build_year(&self) -> u32 {
        self.build_year
    }

    /// Returns the archive's build day field.
    pub fn build_day(&self) -> u32 {
        self.build_day
    }

    /// Returns the archive's description string reference.
    pub fn description_strref(&self) -> StrRef {
        self.description_strref
    }

    /// Returns the archive's localized description strings.
    ///
    /// These are parsed up front: they are kilobyte-scale at most and are
    /// useful metadata for tooling that lists archives.
    pub fn localized_strings(&self) -> &[ErfLocalizedString] {
        &self.localized_strings
    }

    /// Returns whether the archive holds the named resource.
    pub fn contains(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> bool {
        self.lookup.contains_key(&(*resref, resource_type))
    }
}

/// Reads a named region out of the backing section.
///
/// Maps an out-of-bounds region onto the same "exceeds file bounds" wording
/// the eager reader produces for the equivalent failure.
fn read_region<R: Read + Seek>(
    section: &SectionReader<R>,
    offset: u64,
    len: u64,
    name: &str,
) -> Result<Vec<u8>, ErfBinaryError> {
    section
        .section(offset, len)
        .ok_or_else(|| ErfBinaryError::InvalidHeader(format!("{name} exceeds file bounds")))?
        .read_all()
        .map_err(ErfBinaryError::Io)
}

/// Widens a table-derived `usize` to `u64` for offset arithmetic.
fn u64_from(value: usize) -> Result<u64, ErfBinaryError> {
    u64::try_from(value)
        .map_err(|_| ErfBinaryError::InvalidHeader("offset exceeds addressable range".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::erf::{read_erf_from_bytes, write_erf_to_vec, Erf, ErfResource};
    use std::io::Cursor;

    const TEST_ERF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.erf"
    ));

    fn index_over(bytes: &[u8]) -> ErfIndex<Cursor<Vec<u8>>> {
        let len = u64::try_from(bytes.len()).expect("fixture fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(bytes.to_vec())));
        ErfIndex::new(SectionReader::whole(source, len)).expect("fixture indexes")
    }

    fn archive_with(resources: Vec<ErfResource>) -> Vec<u8> {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.resources = resources;
        write_erf_to_vec(&erf).expect("archive writes")
    }

    #[test]
    fn indexes_the_same_resources_the_eager_reader_finds() {
        let eager = read_erf_from_bytes(TEST_ERF).expect("fixture parses eagerly");
        let index = index_over(TEST_ERF);

        assert_eq!(index.len(), eager.resources.len());
        assert_eq!(index.file_type(), eager.file_type);

        for resource in &eager.resources {
            let bytes = index
                .resolve(&resource.resref, resource.resource_type)
                .expect("resolve succeeds")
                .expect("resource is present");
            assert_eq!(bytes, resource.data, "bytes differ for {}", resource.resref);
        }
    }

    #[test]
    fn a_missing_resource_is_a_clean_miss_not_an_error() {
        let index = index_over(TEST_ERF);
        let absent = ResRef::new("nope").expect("valid resref");

        let found = index
            .resolve(&absent, ResourceTypeCode::from_raw_id(0xFFFF))
            .expect("a miss is not an error");

        assert!(found.is_none());
        assert!(!index.contains(&absent, ResourceTypeCode::from_raw_id(0xFFFF)));
    }

    #[test]
    fn iterating_yields_every_resource_with_its_bytes() {
        let eager = read_erf_from_bytes(TEST_ERF).expect("fixture parses eagerly");
        let index = index_over(TEST_ERF);

        let collected = index
            .iter_resources()
            .collect::<Result<Vec<_>, _>>()
            .expect("iteration succeeds");

        assert_eq!(collected.len(), eager.resources.len());
        for ((entry, bytes), expected) in collected.iter().zip(&eager.resources) {
            assert_eq!(entry.resref, expected.resref);
            assert_eq!(bytes, &expected.data);
        }
    }

    #[test]
    fn a_nested_archive_is_indexed_in_place() {
        // The save-game shape: an archive stored as a resource inside another.
        let inner_bytes = archive_with(vec![ErfResource {
            resref: ResRef::new("buried").expect("valid resref"),
            resource_type: ResourceTypeCode::from_raw_id(2037),
            data: b"treasure".to_vec(),
        }]);
        let outer_bytes = archive_with(vec![ErfResource {
            resref: ResRef::new("nested").expect("valid resref"),
            resource_type: ResourceTypeCode::from_raw_id(2057),
            data: inner_bytes.clone(),
        }]);

        let outer = index_over(&outer_bytes);
        let window = outer
            .resource_section(
                &ResRef::new("nested").expect("valid resref"),
                ResourceTypeCode::from_raw_id(2057),
            )
            .expect("nested window exists");
        let inner = ErfIndex::new(window).expect("nested archive indexes");

        let bytes = inner
            .resolve(
                &ResRef::new("buried").expect("valid resref"),
                ResourceTypeCode::from_raw_id(2037),
            )
            .expect("nested resolve succeeds")
            .expect("nested resource is present");

        assert_eq!(bytes, b"treasure");
        // The nested index never copied the inner archive out of the outer one.
        assert_eq!(inner.len(), 1);
    }

    #[test]
    fn a_truncated_archive_is_rejected_at_index_time() {
        let truncated = &TEST_ERF[..TEST_ERF.len() / 2];
        let len = u64::try_from(truncated.len()).expect("fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(truncated.to_vec())));

        let result = ErfIndex::new(SectionReader::whole(source, len));

        assert!(result.is_err(), "truncated archive should not index");
    }

    #[test]
    fn entry_metadata_is_available_without_reading_bytes() {
        let index = index_over(TEST_ERF);

        assert!(!index.is_empty());
        for entry in index.entries() {
            assert!(entry.offset + entry.size <= u64::try_from(TEST_ERF.len()).expect("fits"));
        }
    }
}
