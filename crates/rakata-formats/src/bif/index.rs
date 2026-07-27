//! Lazy BIF index: resource tables in memory, entry bytes on demand.
//!
//! The third lazy container, and the one that behaves differently. A BIF
//! stores no resource names: the resref lives in the KEY file, which points
//! into a BIF by `(bif_index, resource_index)`. So lookups here are by
//! position or by resource id, never by name, and the KEY layer supplies the
//! naming.
//!
//! This matters more for BIFs than for the other containers because the base
//! game corpus is a handful of very large archives. Indexing one costs its
//! table; reading the whole thing costs hundreds of megabytes.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::{Arc, Mutex};

use rakata_core::{ResourceId, ResourceTypeCode};

use super::layout::{self, BifHeader};
use super::{BifBinaryError, BifContainer, BifReadOptions, BifResourceStorage, FILE_HEADER_SIZE};
use crate::archive::EntryDefect;
use crate::section_reader::SectionReader;

/// One indexed resource: its identity and where its bytes live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BifIndexEntry {
    /// Resource id linking this entry to a KEY table row.
    pub resource_id: ResourceId,
    /// Resource type code.
    pub resource_type: ResourceTypeCode,
    /// Source table this entry came from.
    pub storage: BifResourceStorage,
    /// Byte offset of the resource data within the archive, as declared by
    /// the resource table.
    pub offset: u64,
    /// Byte length of the resource data, as declared by the resource table.
    pub size: u64,
    /// Set when the entry cannot be read, leaving the rest of the archive
    /// usable. Reading a defective entry returns this as an error.
    pub defect: Option<EntryDefect>,
}

impl BifIndexEntry {
    /// Returns whether this entry's bytes can be read.
    pub fn is_readable(&self) -> bool {
        self.defect.is_none()
    }
}

/// A lazily-read BIF archive.
///
/// Holds both resource tables; payload bytes are read from the backing source
/// on each request.
///
/// BZF (compressed) containers are rejected: their payloads are individually
/// LZMA-packed, so an entry's on-disk length is not its logical length and the
/// byte range alone is not enough to serve a read. Use
/// [`read_bif`](super::read_bif) for those. KotOR's PC corpus ships
/// uncompressed, so this costs nothing on the target platform.
#[derive(Debug)]
pub struct BifIndex<R = File> {
    section: SectionReader<R>,
    entries: Vec<BifIndexEntry>,
    by_resource_id: HashMap<ResourceId, usize>,
}

impl BifIndex<File> {
    /// Opens an archive from disk and indexes it.
    ///
    /// Errors when the file cannot be opened, its tables do not parse, or it
    /// is a BZF container.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, BifBinaryError> {
        Self::open_with_options(path, BifReadOptions::default())
    }

    /// Opens an archive from disk with explicit read options.
    pub fn open_with_options(
        path: impl AsRef<Path>,
        options: BifReadOptions,
    ) -> Result<Self, BifBinaryError> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Self::new_with_options(
            SectionReader::whole(Arc::new(Mutex::new(file)), len),
            options,
        )
    }
}

impl<R: Read + Seek> BifIndex<R> {
    /// Indexes the archive occupying `section`.
    pub fn new(section: SectionReader<R>) -> Result<Self, BifBinaryError> {
        Self::new_with_options(section, BifReadOptions::default())
    }

    /// Indexes the archive occupying `section` with explicit read options.
    ///
    /// Reads both resource tables immediately. A table that will not parse
    /// fails here, because nothing about the archive is knowable without it.
    /// An entry whose declared byte range escapes the archive does not: it is
    /// marked with a defect and the rest stays readable.
    pub fn new_with_options(
        section: SectionReader<R>,
        options: BifReadOptions,
    ) -> Result<Self, BifBinaryError> {
        let header_bytes = read_region(&section, 0, u64_from(FILE_HEADER_SIZE)?, "BIF header")?;
        let header = BifHeader::parse(&header_bytes, options)?;

        if header.container == BifContainer::Bzf {
            return Err(BifBinaryError::InvalidData(
                "BZF containers cannot be indexed lazily because their payloads are compressed; \
                 read them eagerly instead"
                    .into(),
            ));
        }

        let variable_table = read_region(
            &section,
            u64_from(header.variable_table_offset)?,
            u64_from(header.variable_table_size()?)?,
            "variable resource table",
        )?;

        let mut entries = Vec::with_capacity(header.variable_count);
        for index in 0..header.variable_count {
            entries.push(layout::parse_variable_entry(&variable_table, index)?);
        }

        if header.parse_fixed_entries {
            let fixed_table = read_region(
                &section,
                u64_from(header.fixed_table_offset)?,
                u64_from(header.fixed_table_size()?)?,
                "fixed resource table",
            )?;
            for index in 0..header.fixed_count {
                entries.push(layout::parse_fixed_entry(&fixed_table, index)?);
            }
        }

        let mut indexed = Vec::with_capacity(entries.len());
        let mut by_resource_id = HashMap::with_capacity(entries.len());
        for (position, entry) in entries.into_iter().enumerate() {
            let offset = u64_from(entry.data_offset)?;
            let size = u64_from(entry.data_size)?;
            // An entry pointing outside the file poisons only itself: the
            // rest of the archive stays readable, and a caller wanting
            // strictness inspects the defects.
            let defect = EntryDefect::check_bounds(offset, size, section.len());

            let resource_id = ResourceId::from_raw(entry.resource_id);
            // First entry wins on a duplicate id, matching the eager reader's
            // first-match lookup.
            by_resource_id.entry(resource_id).or_insert(position);
            indexed.push(BifIndexEntry {
                resource_id,
                resource_type: entry.resource_type,
                storage: entry.storage,
                offset,
                size,
                defect,
            });
        }

        Ok(Self {
            section,
            entries: indexed,
            by_resource_id,
        })
    }

    /// Reads the bytes of the entry at `position` in table order.
    ///
    /// This is the lookup a KEY table drives: its rows carry the resource's
    /// position within the BIF.
    pub fn read_entry(&self, position: usize) -> Result<Vec<u8>, BifBinaryError> {
        let entry = self.entries.get(position).ok_or_else(|| {
            BifBinaryError::InvalidData(format!("resource index {position} is out of range"))
        })?;
        if let Some(defect) = &entry.defect {
            return Err(BifBinaryError::InvalidHeader(format!(
                "resource data[{position}] (id {}) is unreadable: {defect}",
                entry.resource_id.raw()
            )));
        }
        self.entry_section(position)
            .ok_or_else(|| {
                BifBinaryError::InvalidHeader(format!(
                    "resource data[{position}] exceeds file bounds"
                ))
            })
            .and_then(|section| {
                section.read_all().map_err(|source| {
                    BifBinaryError::InvalidData(format!(
                        "failed reading {} bytes for resource id {}: {source}",
                        entry.size,
                        entry.resource_id.raw()
                    ))
                })
            })
    }

    /// Reads the bytes of the resource carrying `resource_id`.
    ///
    /// Returns `Ok(None)` when no entry carries that id, and `Err` only when a
    /// matching entry exists but its bytes cannot be read.
    pub fn resolve_by_id(
        &self,
        resource_id: ResourceId,
    ) -> Result<Option<Vec<u8>>, BifBinaryError> {
        let Some(position) = self.by_resource_id.get(&resource_id) else {
            return Ok(None);
        };
        self.read_entry(*position).map(Some)
    }

    /// Returns a window over the entry's bytes without reading them.
    ///
    /// Returns `None` when `position` is out of range or the entry carries a
    /// defect.
    pub fn entry_section(&self, position: usize) -> Option<SectionReader<R>> {
        let entry = self.entries.get(position)?;
        if entry.defect.is_some() {
            return None;
        }
        self.section.section(entry.offset, entry.size)
    }

    /// Iterates every resource, pairing its entry with freshly-read bytes.
    ///
    /// Each item is read on demand, so a caller that stops early pays only for
    /// what it consumed.
    pub fn iter_resources(
        &self,
    ) -> impl Iterator<Item = Result<(&BifIndexEntry, Vec<u8>), BifBinaryError>> + '_ {
        self.entries
            .iter()
            .enumerate()
            .map(move |(position, entry)| self.read_entry(position).map(|bytes| (entry, bytes)))
    }
}

impl<R> BifIndex<R> {
    /// Returns the indexed entries in table order.
    pub fn entries(&self) -> &[BifIndexEntry] {
        &self.entries
    }

    /// Returns the entry at `position` without reading its bytes.
    pub fn entry(&self, position: usize) -> Option<&BifIndexEntry> {
        self.entries.get(position)
    }

    /// Returns the number of indexed resources.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the archive holds no resources.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns whether the archive holds a resource with `resource_id`.
    ///
    /// True even when the entry is defective: the archive claims the resource
    /// exists, it just cannot be read.
    pub fn contains_id(&self, resource_id: ResourceId) -> bool {
        self.by_resource_id.contains_key(&resource_id)
    }

    /// Iterates the entries that cannot be read, with their table positions.
    ///
    /// Whatever mounts this archive is expected to surface these rather than
    /// let a partially-readable archive pass as intact.
    pub fn defects(&self) -> impl Iterator<Item = (usize, &BifIndexEntry, &EntryDefect)> + '_ {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| entry.defect.as_ref().map(|d| (index, entry, d)))
    }

    /// Returns whether any entry in the archive is unreadable.
    pub fn has_defects(&self) -> bool {
        self.entries.iter().any(|entry| entry.defect.is_some())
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
) -> Result<Vec<u8>, BifBinaryError> {
    section
        .section(offset, len)
        .ok_or_else(|| BifBinaryError::InvalidHeader(format!("{name} exceeds file bounds")))?
        .read_all()
        .map_err(BifBinaryError::Io)
}

/// Widens a table-derived `usize` to `u64` for offset arithmetic.
fn u64_from(value: usize) -> Result<u64, BifBinaryError> {
    u64::try_from(value)
        .map_err(|_| BifBinaryError::InvalidHeader("offset exceeds addressable range".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bif::read_bif_from_bytes;
    use std::io::Cursor;

    const K1_PLAYER_BIF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/k1_player.bif"
    ));

    fn index_over(bytes: &[u8]) -> BifIndex<Cursor<Vec<u8>>> {
        let len = u64::try_from(bytes.len()).expect("fixture fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(bytes.to_vec())));
        BifIndex::new(SectionReader::whole(source, len)).expect("fixture indexes")
    }

    #[test]
    fn indexes_the_same_resources_the_eager_reader_finds() {
        let eager = read_bif_from_bytes(K1_PLAYER_BIF).expect("fixture parses eagerly");
        let index = index_over(K1_PLAYER_BIF);

        assert_eq!(index.len(), eager.resources.len());

        for (position, expected) in eager.resources.iter().enumerate() {
            let entry = index.entry(position).expect("entry exists");
            assert_eq!(entry.resource_id, expected.resource_id);
            assert_eq!(entry.resource_type, expected.resource_type);
            assert_eq!(entry.storage, expected.storage);

            let bytes = index.read_entry(position).expect("read succeeds");
            assert_eq!(bytes, expected.data, "bytes differ at position {position}");
        }
    }

    #[test]
    fn resolves_by_resource_id() {
        let eager = read_bif_from_bytes(K1_PLAYER_BIF).expect("fixture parses eagerly");
        let index = index_over(K1_PLAYER_BIF);
        let first = eager.resources.first().expect("fixture has resources");

        let bytes = index
            .resolve_by_id(first.resource_id)
            .expect("resolve succeeds")
            .expect("resource is present");

        assert_eq!(bytes, first.data);
        assert!(index.contains_id(first.resource_id));
    }

    #[test]
    fn an_unknown_resource_id_is_a_clean_miss_not_an_error() {
        let index = index_over(K1_PLAYER_BIF);
        let absent = ResourceId::from_raw(u32::MAX);

        let found = index.resolve_by_id(absent).expect("a miss is not an error");

        assert!(found.is_none());
        assert!(!index.contains_id(absent));
    }

    #[test]
    fn iterating_yields_every_resource_with_its_bytes() {
        let eager = read_bif_from_bytes(K1_PLAYER_BIF).expect("fixture parses eagerly");
        let index = index_over(K1_PLAYER_BIF);

        let collected = index
            .iter_resources()
            .collect::<Result<Vec<_>, _>>()
            .expect("iteration succeeds");

        assert_eq!(collected.len(), eager.resources.len());
        for ((entry, bytes), expected) in collected.iter().zip(&eager.resources) {
            assert_eq!(entry.resource_id, expected.resource_id);
            assert_eq!(bytes, &expected.data);
        }
    }

    #[test]
    fn one_out_of_bounds_entry_does_not_cost_the_whole_archive() {
        // Point the first resource past the end, leaving both tables intact.
        let mut bytes = K1_PLAYER_BIF.to_vec();
        let header = crate::bif::layout::BifHeader::parse(&bytes, BifReadOptions::default())
            .expect("fixture header parses");
        let data_offset_field = header.variable_table_offset + 4;
        bytes[data_offset_field..data_offset_field + 4].copy_from_slice(&u32::MAX.to_le_bytes());

        let index = index_over(&bytes);
        let eager_count = read_bif_from_bytes(K1_PLAYER_BIF)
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
        // Which of the two depends on where the cut lands: losing the tables
        // makes the archive unknowable, while losing only payload leaves the
        // tables describing entries that now point past the end.
        let truncated = &K1_PLAYER_BIF[..K1_PLAYER_BIF.len() / 2];
        let len = u64::try_from(truncated.len()).expect("fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(truncated.to_vec())));

        match BifIndex::new(SectionReader::whole(source, len)) {
            Err(_) => {}
            Ok(index) => assert!(
                index.has_defects(),
                "a truncated archive must not index clean"
            ),
        }
    }

    #[test]
    fn a_bzf_container_is_refused_with_a_pointer_to_the_eager_reader() {
        // A BZF header is enough: the refusal happens before any table read.
        let mut bytes = vec![0u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"BZF ");
        bytes[4..8].copy_from_slice(b"V1  ");
        let len = u64::try_from(bytes.len()).expect("fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(bytes)));

        let result = BifIndex::new(SectionReader::whole(source, len));

        let message = result
            .map(|index| index.len())
            .expect_err("BZF must be refused")
            .to_string();
        assert!(
            message.contains("compressed") || message.contains("bzf") || message.contains("BZF"),
            "refusal should explain why: {message}"
        );
    }
}
