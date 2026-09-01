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
//!
//! ## Compressed archives
//!
//! Compression is stated by the caller rather than guessed: path constructors
//! read it off the filename, windowed constructors take it explicitly. That is
//! forced by the format, which offers no internal discriminator at all -- see
//! `docs/src/formats/archives/bif.md` for why. Guessing structurally would be
//! worse than useless here anyway, now that an out-of-bounds entry is a
//! tolerated state rather than a contradiction.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::{Arc, Mutex};

use rakata_core::{ResourceId, ResourceTypeCode};

use super::layout::{self, BifHeader};
#[cfg(feature = "bzf")]
use super::LZMA_ALONE_HEADER_SIZE;
use super::{BifBinaryError, BifContainer, BifReadOptions, BifResourceStorage, FILE_HEADER_SIZE};

/// Extension marking an archive whose payloads are LZMA-compressed.
const COMPRESSED_EXTENSION: &str = "bzf";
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
    ///
    /// For a compressed archive this is the *uncompressed* length; the bytes
    /// on disk occupy [`Self::packed_size`] instead.
    pub size: u64,
    /// Byte length the resource actually occupies on disk.
    ///
    /// Equal to `size` for an uncompressed archive.
    pub packed_size: u64,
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
/// Compressed archives are supported behind the `bzf` feature: each entry's
/// packed extent is derived from offset ordering and decompressed on read, so
/// the owned-bytes contract is identical either way and callers need not care
/// which kind they mounted.
#[derive(Debug)]
pub struct BifIndex<R = File> {
    section: SectionReader<R>,
    container: BifContainer,
    entries: Vec<BifIndexEntry>,
    by_resource_id: HashMap<ResourceId, usize>,
}

impl BifIndex<File> {
    /// Opens an archive from disk and indexes it.
    ///
    /// Compression is inferred from the path: a `.bzf` extension
    /// (case-insensitive) means LZMA-compressed payloads, anything else means
    /// plain. That is the only signal shipping data carries — the file
    /// signature is `BIFF` either way — so it is read here rather than
    /// guessed from content.
    ///
    /// # Errors
    ///
    /// The same as [`Self::open_with_options`] under the default options.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, BifBinaryError> {
        Self::open_with_options(path, BifReadOptions::default())
    }

    /// Opens an archive from disk with explicit read options.
    ///
    /// Compression is inferred from the path as in [`Self::open`].
    ///
    /// # Errors
    ///
    /// [`BifBinaryError::Io`] when `path` will not open or its length cannot
    /// be read, and whatever [`Self::new_with_options`] reports for the file
    /// it opened. A `.bzf` path with the `bzf` feature off fails there, as
    /// [`BifBinaryError::BzfFeatureDisabled`].
    pub fn open_with_options(
        path: impl AsRef<Path>,
        options: BifReadOptions,
    ) -> Result<Self, BifBinaryError> {
        let path = path.as_ref();
        let container = container_for_path(path);
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Self::new_with_options(
            SectionReader::whole(Arc::new(Mutex::new(file)), len),
            container,
            options,
        )
    }
}

/// Returns the container kind a path's extension denotes.
fn container_for_path(path: &Path) -> BifContainer {
    let compressed = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(COMPRESSED_EXTENSION));
    if compressed {
        BifContainer::Bzf
    } else {
        BifContainer::Biff
    }
}

impl<R: Read + Seek> BifIndex<R> {
    /// Indexes an uncompressed archive occupying `section`.
    ///
    /// # Errors
    ///
    /// The same as [`Self::new_with_options`] for a
    /// [`BifContainer::Biff`](crate::bif::BifContainer::Biff) archive under
    /// the default options.
    pub fn new(section: SectionReader<R>) -> Result<Self, BifBinaryError> {
        Self::new_with_options(section, BifContainer::Biff, BifReadOptions::default())
    }

    /// Indexes an archive occupying `section`, stating its container kind.
    ///
    /// Windowed constructors take the kind explicitly because a window has no
    /// filename to read it from.
    ///
    /// # Errors
    ///
    /// The same as [`Self::new_with_options`] under the default options.
    pub fn new_with_container(
        section: SectionReader<R>,
        container: BifContainer,
    ) -> Result<Self, BifBinaryError> {
        Self::new_with_options(section, container, BifReadOptions::default())
    }

    /// Indexes the archive occupying `section` with explicit read options.
    ///
    /// Reads both resource tables immediately. A table that will not parse
    /// fails here, because nothing about the archive is knowable without it.
    /// An entry whose declared byte range escapes the archive does not: it is
    /// marked with a defect and the rest stays readable.
    ///
    /// # Errors
    ///
    /// [`BifBinaryError::InvalidHeader`] when the header or either table
    /// escapes the section's bounds or the two entry counts sum past `u32`,
    /// and [`BifBinaryError::InvalidMagic`] or
    /// [`BifBinaryError::InvalidVersion`] for a signature or version
    /// `options.input` does not accept.
    ///
    /// [`BifBinaryError::BzfFeatureDisabled`] when `container` is
    /// [`Bzf`](crate::bif::BifContainer::Bzf) and the crate was built without
    /// the `bzf` feature. Indexing does not decompress anything, so this is
    /// refused up front rather than at the first read.
    ///
    /// [`BifBinaryError::Io`] when the backing source fails.
    pub fn new_with_options(
        section: SectionReader<R>,
        container: BifContainer,
        options: BifReadOptions,
    ) -> Result<Self, BifBinaryError> {
        if container == BifContainer::Bzf && !cfg!(feature = "bzf") {
            return Err(BifBinaryError::BzfFeatureDisabled);
        }
        let header_bytes = read_region(&section, 0, u64_from(FILE_HEADER_SIZE)?, "BIF header")?;
        let header = BifHeader::parse(&header_bytes, options)?;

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

        // A compressed archive stores no packed length, so the on-disk extent
        // of each entry is derived from where the next one begins.
        let file_len = usize::try_from(section.len()).map_err(|_| {
            BifBinaryError::InvalidHeader("archive length exceeds addressable range".into())
        })?;
        let packed = if container == BifContainer::Bzf {
            Some(layout::packed_sizes(&entries, file_len)?)
        } else {
            None
        };

        let mut indexed = Vec::with_capacity(entries.len());
        let mut by_resource_id = HashMap::with_capacity(entries.len());
        for (position, entry) in entries.into_iter().enumerate() {
            let offset = u64_from(entry.data_offset)?;
            let size = u64_from(entry.data_size)?;
            let packed_size = match &packed {
                Some(packed) => u64_from(packed[position])?,
                None => size,
            };
            // An entry pointing outside the file poisons only itself: the
            // rest of the archive stays readable, and a caller wanting
            // strictness inspects the defects. The packed extent is what
            // occupies the file, so that is what gets bounds-checked.
            let defect = EntryDefect::check_bounds(offset, packed_size, section.len());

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
                packed_size,
                defect,
            });
        }

        Ok(Self {
            section,
            container,
            entries: indexed,
            by_resource_id,
        })
    }

    /// Reads the bytes of the entry at `position` in table order.
    ///
    /// This is the lookup a KEY table drives: its rows carry the resource's
    /// position within the BIF.
    ///
    /// # Errors
    ///
    /// [`BifBinaryError::InvalidData`] when `position` is past the end of the
    /// table or the backing read comes up short, and
    /// [`BifBinaryError::InvalidHeader`] when the entry carries the defect
    /// [`Self::new_with_options`] leaves on one whose range escapes the
    /// archive.
    ///
    /// For a `BZF ` archive the payload is decompressed here rather than at
    /// index time, so [`BifBinaryError::InvalidData`] also covers a declared
    /// length beyond addressable memory and an LZMA stream that will not
    /// decode. A plain `BIFF` entry has neither failure.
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
        let raw = self
            .entry_section(position)
            .ok_or_else(|| {
                BifBinaryError::InvalidHeader(format!(
                    "resource data[{position}] exceeds file bounds"
                ))
            })?
            .read_all()
            .map_err(|source| {
                BifBinaryError::InvalidData(format!(
                    "failed reading {} bytes for resource id {}: {source}",
                    entry.packed_size,
                    entry.resource_id.raw()
                ))
            })?;

        match self.container {
            BifContainer::Biff => Ok(raw),
            BifContainer::Bzf => {
                let expected = usize::try_from(entry.size).map_err(|_| {
                    BifBinaryError::InvalidData(format!(
                        "resource data[{position}] declares a length beyond addressable memory"
                    ))
                })?;
                decompress_payload(&raw, expected)
            }
        }
    }

    /// Returns the container kind this archive was opened as.
    pub fn container(&self) -> BifContainer {
        self.container
    }

    /// Reads the bytes of the resource carrying `resource_id`.
    ///
    /// Returns `Ok(None)` when no entry carries that id.
    ///
    /// # Errors
    ///
    /// Only once the lookup has matched, so an error here means a damaged
    /// archive rather than a miss: the terms [`Self::read_entry`] gives.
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
        self.section.section(entry.offset, entry.packed_size)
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

/// Decompresses one LZMA-alone payload to its declared length.
///
/// Compressed entries are stored as a bare LZMA-alone stream: a 5-byte header
/// carrying the properties byte and dictionary size, then the compressed data,
/// with no trailing length field. The uncompressed length lives in the entry
/// table instead, which is why it has to be supplied here.
///
/// The header is read from the payload rather than assumed. Hardcoding the
/// observed values would decode the archives that have been looked at and
/// silently mis-decode any encoder that chose differently.
#[cfg(feature = "bzf")]
fn decompress_payload(payload: &[u8], expected: usize) -> Result<Vec<u8>, BifBinaryError> {
    use std::io::Cursor;

    use lzma_rust2::LzmaReader;

    if expected == 0 {
        return Ok(Vec::new());
    }
    if payload.len() < LZMA_ALONE_HEADER_SIZE {
        return Err(BifBinaryError::InvalidData(format!(
            "compressed payload is {} bytes, too short to carry an LZMA header",
            payload.len()
        )));
    }

    let properties = payload[0];
    let dictionary_size = u32::from_le_bytes(
        payload[1..5]
            .try_into()
            .expect("4-byte slice of a 5-byte header"),
    );
    // The properties byte packs the three coder parameters as
    // `(pb * 5 + lp) * 9 + lc`, the standard LZMA encoding.
    let mut packed = u32::from(properties);
    let literal_context = packed % 9;
    packed /= 9;
    let literal_position = packed % 5;
    let position = packed / 5;

    let mut reader = LzmaReader::new(
        Cursor::new(&payload[LZMA_ALONE_HEADER_SIZE..]),
        u64::try_from(expected).expect("usize fits in u64 on supported targets"),
        literal_context,
        literal_position,
        position,
        dictionary_size,
        None,
    )
    .map_err(|error| {
        BifBinaryError::InvalidData(format!("failed to initialize the payload decoder: {error}"))
    })?;

    let mut out = Vec::with_capacity(expected);
    reader.read_to_end(&mut out).map_err(|error| {
        BifBinaryError::InvalidData(format!("failed to decode a compressed payload: {error}"))
    })?;
    if out.len() != expected {
        return Err(BifBinaryError::InvalidData(format!(
            "decoded payload length mismatch (expected {expected}, got {})",
            out.len()
        )));
    }
    Ok(out)
}

/// Stand-in used when the `bzf` feature is off.
///
/// Unreachable in practice: opening a compressed archive already fails with
/// [`BifBinaryError::BzfFeatureDisabled`].
#[cfg(not(feature = "bzf"))]
fn decompress_payload(_payload: &[u8], _expected: usize) -> Result<Vec<u8>, BifBinaryError> {
    Err(BifBinaryError::BzfFeatureDisabled)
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

    #[cfg(feature = "bzf")]
    #[test]
    fn a_synthesized_compressed_archive_round_trips() {
        use crate::bif::{write_bif_to_vec, Bif, BifContainer};

        let mut bif = Bif::new();
        bif.container = BifContainer::Bzf;
        // Repetitive content so compression actually shortens it, proving the
        // read went through the decoder rather than past it.
        let payload = b"MAXLAYOUT ".repeat(64);
        bif.push_resource(
            ResourceId::from_raw(0x0010_0000),
            ResourceTypeCode::from_raw_id(3000),
            payload.clone(),
        );
        bif.push_resource(
            ResourceId::from_raw(0x0010_0001),
            ResourceTypeCode::from_raw_id(3000),
            b"short".to_vec(),
        );
        let bytes = write_bif_to_vec(&bif).expect("compressed archive writes");

        let len = u64::try_from(bytes.len()).expect("fits in u64");
        let source = Arc::new(Mutex::new(Cursor::new(bytes)));
        let index =
            BifIndex::new_with_container(SectionReader::whole(source, len), BifContainer::Bzf)
                .expect("compressed archive indexes");

        assert_eq!(index.container(), BifContainer::Bzf);
        assert_eq!(index.len(), 2);

        let first = index.entry(0).expect("entry present");
        assert_eq!(usize::try_from(first.size).expect("fits"), payload.len());
        assert!(
            first.packed_size < first.size,
            "the payload should be smaller on disk than decompressed"
        );

        assert_eq!(index.read_entry(0).expect("first decodes"), payload);
        assert_eq!(index.read_entry(1).expect("second decodes"), b"short");
    }

    /// Reads a real compressed archive when one is supplied out of band.
    ///
    /// Shipping archives cannot be committed here, so this is opt-in: point
    /// `RAKATA_BZF_FIXTURE` at an extracted `.bzf` and the test runs against
    /// ground truth instead of this crate's own encoder output. Skipped
    /// otherwise: a synthesized fixture only proves the encoder and the
    /// decoder agree with each other.
    #[cfg(feature = "bzf")]
    #[test]
    fn a_real_compressed_archive_decodes_when_one_is_provided() {
        let Ok(path) = std::env::var("RAKATA_BZF_FIXTURE") else {
            return;
        };

        let index = BifIndex::open(&path).expect("real archive indexes");
        assert_eq!(
            index.container(),
            BifContainer::Bzf,
            "a .bzf path must be inferred as compressed"
        );
        assert!(!index.is_empty(), "real archive should hold resources");
        assert!(
            !index.has_defects(),
            "a healthy archive must not report defects; \
             every entry unreadable would mean the container was misread"
        );

        // Declared sizes exceeding the file is the signature of compression.
        let declared: u64 = index.entries().iter().map(|entry| entry.size).sum();
        let packed: u64 = index.entries().iter().map(|entry| entry.packed_size).sum();
        assert!(
            declared > packed,
            "declared {declared} should exceed packed {packed} in a compressed archive"
        );

        for position in 0..index.len() {
            let entry = index.entry(position).expect("entry present");
            let data = index
                .read_entry(position)
                .unwrap_or_else(|error| panic!("entry {position} failed to decode: {error}"));
            assert_eq!(
                u64::try_from(data.len()).expect("fits"),
                entry.size,
                "entry {position} decoded to the wrong length"
            );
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
}
