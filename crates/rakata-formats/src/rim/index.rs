//! Lazy RIM index: the key table in memory, entry bytes on demand.
//!
//! The counterpart to [`ErfIndex`](crate::erf::ErfIndex) for the other
//! archive container KotOR modules are built from. Same trade: parse the key
//! table once, read a resource's bytes only when asked. A module's `_s.rim`
//! and `_a.rim` are often larger than the handful of resources any one lookup
//! touches, so mounting one should not cost the whole file.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::{Arc, Mutex};

use rakata_core::{ResRef, ResourceTypeCode};

use super::layout::{self, RimHeader};
use super::{RimBinaryError, RimReadOptions, FILE_HEADER_SIZE};
use crate::archive::EntryDefect;
use crate::section_reader::SectionReader;

/// One indexed resource: its identity and where its bytes live.
///
/// Offsets are relative to the start of the archive, which for an archive
/// nested inside another is the start of its window rather than the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RimIndexEntry {
    /// Resource name.
    pub resref: ResRef,
    /// Resource type code.
    pub resource_type: ResourceTypeCode,
    /// Byte offset of the resource data within the archive, as declared by
    /// the key table.
    pub offset: u64,
    /// Byte length of the resource data, as declared by the key table.
    pub size: u64,
    /// Set when the entry cannot be read, leaving the rest of the archive
    /// usable. Reading a defective entry returns this as an error.
    pub defect: Option<EntryDefect>,
}

impl RimIndexEntry {
    /// Returns whether this entry's bytes can be read.
    pub fn is_readable(&self) -> bool {
        self.defect.is_none()
    }
}

/// A lazily-read RIM archive.
///
/// Holds the archive's key table and reserved header fields; resource bytes
/// are read from the backing source on each request.
#[derive(Debug)]
pub struct RimIndex<R = File> {
    section: SectionReader<R>,
    reserved_0x08: u32,
    reserved_0x14: u32,
    reserved_0x18: [u8; 96],
    entries: Vec<RimIndexEntry>,
    lookup: HashMap<(ResRef, ResourceTypeCode), usize>,
}

impl RimIndex<File> {
    /// Opens an archive from disk and indexes it.
    ///
    /// # Errors
    ///
    /// The same as [`Self::open_with_options`] under the default options.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, RimBinaryError> {
        Self::open_with_options(path, RimReadOptions::default())
    }

    /// Opens an archive from disk with explicit read options.
    ///
    /// # Errors
    ///
    /// [`RimBinaryError::Io`] when `path` will not open or its length cannot
    /// be read, and whatever [`Self::new_with_options`] reports for the file
    /// it opened.
    pub fn open_with_options(
        path: impl AsRef<Path>,
        options: RimReadOptions,
    ) -> Result<Self, RimBinaryError> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Self::new_with_options(
            SectionReader::whole(Arc::new(Mutex::new(file)), len),
            options,
        )
    }
}

impl<R: Read + Seek> RimIndex<R> {
    /// Indexes the archive occupying `section`.
    ///
    /// # Errors
    ///
    /// The same as [`Self::new_with_options`] under the default options.
    pub fn new(section: SectionReader<R>) -> Result<Self, RimBinaryError> {
        Self::new_with_options(section, RimReadOptions::default())
    }

    /// Indexes the archive occupying `section` with explicit read options.
    ///
    /// Reads the header and key table immediately. A table that will not
    /// parse fails here, because nothing about the archive is knowable
    /// without it. An entry whose declared byte range escapes the archive
    /// does not: it is marked with a defect and the rest stays readable.
    ///
    /// # Errors
    ///
    /// [`RimBinaryError::InvalidHeader`] when the header or key table escapes
    /// the section's bounds, and [`RimBinaryError::InvalidMagic`] or
    /// [`RimBinaryError::InvalidVersion`] for a signature or version
    /// `options.input` does not accept. A zero `keys_offset` is one of these
    /// under
    /// [`StrictExplicitOffsets`](crate::rim::RimReadMode::StrictExplicitOffsets)
    /// and not under `CanonicalK1`.
    ///
    /// [`RimBinaryError::InvalidData`] when a key entry will not parse,
    /// [`RimBinaryError::InvalidResRef`] for an entry name that is not a valid
    /// resref, [`RimBinaryError::TextDecoding`] for a name that is not valid
    /// text in the archive's encoding, and [`RimBinaryError::Io`] when the
    /// backing source fails.
    pub fn new_with_options(
        section: SectionReader<R>,
        options: RimReadOptions,
    ) -> Result<Self, RimBinaryError> {
        let header_bytes = read_region(&section, 0, u64_from(FILE_HEADER_SIZE)?, "RIM header")?;
        let header = RimHeader::parse(&header_bytes, options)?;

        let keys_table = read_region(
            &section,
            u64_from(header.keys_offset)?,
            u64_from(header.keys_table_size()?)?,
            "keys table",
        )?;

        let mut entries = Vec::with_capacity(header.entry_count);
        let mut lookup = HashMap::with_capacity(header.entry_count);
        for key_index in 0..header.entry_count {
            let key = layout::parse_key_entry(&keys_table, key_index)?;
            let offset = u64_from(key.data_offset)?;
            let size = u64_from(key.data_size)?;
            // An entry pointing outside the file poisons only itself: the
            // rest of the archive stays readable, and a caller wanting
            // strictness inspects the defects.
            let defect = EntryDefect::check_bounds(offset, size, section.len());

            // First entry wins on a duplicate name, matching the eager
            // reader's first-match lookup.
            lookup
                .entry((key.resref, key.resource_type))
                .or_insert(entries.len());
            entries.push(RimIndexEntry {
                resref: key.resref,
                resource_type: key.resource_type,
                offset,
                size,
                defect,
            });
        }

        Ok(Self {
            section,
            reserved_0x08: header.reserved_0x08,
            reserved_0x14: header.reserved_0x14,
            reserved_0x18: header.reserved_0x18,
            entries,
            lookup,
        })
    }

    /// Reads the bytes of the resource named `resref` with `resource_type`.
    ///
    /// Returns `Ok(None)` when the archive holds no such resource.
    ///
    /// # Errors
    ///
    /// Only once the lookup has matched, so an error here means a damaged
    /// archive rather than a miss: the terms [`Self::read_entry`] gives.
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Result<Option<Vec<u8>>, RimBinaryError> {
        let Some(index) = self.lookup.get(&(*resref, resource_type)) else {
            return Ok(None);
        };
        self.read_entry(*index).map(Some)
    }

    /// Reads the bytes of the entry at `index` in table order.
    ///
    /// # Errors
    ///
    /// [`RimBinaryError::InvalidData`] when `index` is past the end of the
    /// table or the backing read comes up short,
    /// [`RimBinaryError::InvalidHeader`] when the entry carries the defect
    /// [`Self::new_with_options`] leaves on one whose range escapes the
    /// archive, and [`RimBinaryError::Io`] when the source fails.
    pub fn read_entry(&self, index: usize) -> Result<Vec<u8>, RimBinaryError> {
        let entry = self.entries.get(index).ok_or_else(|| {
            RimBinaryError::InvalidData(format!("resource index {index} is out of range"))
        })?;
        if let Some(defect) = &entry.defect {
            return Err(RimBinaryError::InvalidHeader(format!(
                "resource data[{index}] ({}) is unreadable: {defect}",
                entry.resref
            )));
        }
        self.entry_section(index)
            .ok_or_else(|| {
                RimBinaryError::InvalidHeader(format!("resource data[{index}] exceeds file bounds"))
            })
            .and_then(|section| {
                section.read_all().map_err(|source| {
                    RimBinaryError::InvalidData(format!(
                        "failed reading {} bytes for {}: {source}",
                        entry.size, entry.resref
                    ))
                })
            })
    }

    /// Returns a window over the entry's bytes without reading them.
    ///
    /// Returns `None` when `index` is out of range or the entry carries a
    /// defect.
    pub fn entry_section(&self, index: usize) -> Option<SectionReader<R>> {
        let entry = self.entries.get(index)?;
        if entry.defect.is_some() {
            return None;
        }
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
    ) -> impl Iterator<Item = Result<(&RimIndexEntry, Vec<u8>), RimBinaryError>> + '_ {
        self.entries
            .iter()
            .enumerate()
            .map(move |(index, entry)| self.read_entry(index).map(|bytes| (entry, bytes)))
    }
}

impl<R> RimIndex<R> {
    /// Returns the indexed entries in table order.
    pub fn entries(&self) -> &[RimIndexEntry] {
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

    /// Returns whether the archive holds the named resource.
    ///
    /// True even when the entry is defective: the archive claims the resource
    /// exists, it just cannot be read.
    pub fn contains(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> bool {
        self.lookup.contains_key(&(*resref, resource_type))
    }

    /// Iterates the entries that cannot be read, with their table positions.
    ///
    /// Whatever mounts this archive is expected to surface these rather than
    /// let a partially-readable archive pass as intact.
    pub fn defects(&self) -> impl Iterator<Item = (usize, &RimIndexEntry, &EntryDefect)> + '_ {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| entry.defect.as_ref().map(|d| (index, entry, d)))
    }

    /// Returns whether any entry in the archive is unreadable.
    pub fn has_defects(&self) -> bool {
        self.entries.iter().any(|entry| entry.defect.is_some())
    }

    /// Returns the reserved header word at `0x08`.
    ///
    /// Preserved so a writer can reproduce the archive's header verbatim.
    pub fn reserved_0x08(&self) -> u32 {
        self.reserved_0x08
    }

    /// Returns the reserved header word at `0x14`.
    pub fn reserved_0x14(&self) -> u32 {
        self.reserved_0x14
    }

    /// Returns the reserved header block at `0x18`.
    pub fn reserved_0x18(&self) -> &[u8; 96] {
        &self.reserved_0x18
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
) -> Result<Vec<u8>, RimBinaryError> {
    section
        .section(offset, len)
        .ok_or_else(|| RimBinaryError::InvalidHeader(format!("{name} exceeds file bounds")))?
        .read_all()
        .map_err(RimBinaryError::Io)
}

/// Widens a table-derived `usize` to `u64` for offset arithmetic.
fn u64_from(value: usize) -> Result<u64, RimBinaryError> {
    u64::try_from(value)
        .map_err(|_| RimBinaryError::InvalidHeader("offset exceeds addressable range".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rim::read_rim_from_bytes;
    use std::io::Cursor;

    const TEST_RIM: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.rim"
    ));

    fn index_over(bytes: &[u8]) -> RimIndex<Cursor<Vec<u8>>> {
        let len = u64::try_from(bytes.len()).expect("fixture fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(bytes.to_vec())));
        RimIndex::new(SectionReader::whole(source, len)).expect("fixture indexes")
    }

    #[test]
    fn indexes_the_same_resources_the_eager_reader_finds() {
        let eager = read_rim_from_bytes(TEST_RIM).expect("fixture parses eagerly");
        let index = index_over(TEST_RIM);

        assert_eq!(index.len(), eager.resources.len());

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
        let index = index_over(TEST_RIM);
        let absent = ResRef::new("nope").expect("valid resref");

        let found = index
            .resolve(&absent, ResourceTypeCode::from_raw_id(0xFFFF))
            .expect("a miss is not an error");

        assert!(found.is_none());
        assert!(!index.contains(&absent, ResourceTypeCode::from_raw_id(0xFFFF)));
    }

    #[test]
    fn iterating_yields_every_resource_with_its_bytes() {
        let eager = read_rim_from_bytes(TEST_RIM).expect("fixture parses eagerly");
        let index = index_over(TEST_RIM);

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
    fn reserved_header_fields_survive_indexing() {
        let eager = read_rim_from_bytes(TEST_RIM).expect("fixture parses eagerly");
        let index = index_over(TEST_RIM);

        assert_eq!(index.reserved_0x08(), eager.reserved_0x08);
        assert_eq!(index.reserved_0x14(), eager.reserved_0x14);
        assert_eq!(index.reserved_0x18(), &eager.reserved_0x18);
    }

    #[test]
    fn one_out_of_bounds_entry_does_not_cost_the_whole_archive() {
        // Point the first resource past the end, leaving the key table
        // intact: the salvage case a damaged archive presents.
        let mut bytes = TEST_RIM.to_vec();
        let header = crate::rim::layout::RimHeader::parse(&bytes, RimReadOptions::default())
            .expect("fixture header parses");
        let data_offset_field = header.keys_offset + 24;
        bytes[data_offset_field..data_offset_field + 4].copy_from_slice(&u32::MAX.to_le_bytes());

        let index = index_over(&bytes);
        let eager_count = read_rim_from_bytes(TEST_RIM)
            .expect("fixture parses eagerly")
            .resources
            .len();

        assert_eq!(index.len(), eager_count);
        assert_eq!(index.defects().count(), 1);

        let (position, entry, _) = index.defects().next().expect("one defect");
        assert!(!entry.is_readable());
        assert!(index.read_entry(position).is_err());
        assert!(index.entry_section(position).is_none());

        for other in 0..index.len() {
            if other != position {
                assert!(index.read_entry(other).is_ok(), "entry {other} should read");
            }
        }
    }

    #[test]
    fn a_truncated_archive_either_fails_to_index_or_reports_defects() {
        // Which of the two depends on where the cut lands: losing the table
        // makes the archive unknowable, while losing only payload leaves the
        // table describing entries that now point past the end.
        let truncated = &TEST_RIM[..TEST_RIM.len() / 2];
        let len = u64::try_from(truncated.len()).expect("fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(truncated.to_vec())));

        match RimIndex::new(SectionReader::whole(source, len)) {
            Err(_) => {}
            Ok(index) => assert!(
                index.has_defects(),
                "a truncated archive must not index clean"
            ),
        }
    }
}
