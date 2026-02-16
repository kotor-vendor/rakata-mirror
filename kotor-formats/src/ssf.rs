//! SSF binary reader and writer.
//!
//! SSF (sound set file) resources map predefined sound-event slots to TLK
//! string references (`StrRef`).
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (12 bytes)            |
//! +------------------------------+ sound_table_offset (typically 12)
//! | Sound table                  |
//! | 28 * int32 strrefs           |
//! +------------------------------+ optional trailing entries
//! | Reserved/extra table values  |
//! | (usually 12 * -1)            |
//! +------------------------------+
//! ```
//!
//! ## Header (12 bytes)
//! ```text
//! 0x00..0x04  magic              "SSF "
//! 0x04..0x08  version            "V1.1"
//! 0x08..0x0C  sound_table_offset (u32)
//! ```
//!
//! ## Sound Table Entry (4 bytes)
//! ```text
//! 0x00..0x04  strref (int32)
//! ```
//!
//! A value of `-1` indicates an unset/absent sound for that slot.

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use kotor_core::StrRef;

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// SSF header size in bytes.
const FILE_HEADER_SIZE: usize = 12;
/// SSF entry size in bytes.
const SOUND_ENTRY_SIZE: usize = 4;
/// Number of core KotOR sound slots.
const SOUND_SLOT_COUNT: usize = 28;
/// Canonical count of trailing reserved entries emitted by PyKotor writer.
const CANONICAL_RESERVED_ENTRY_COUNT: usize = 12;
/// SSF file signature.
const SSF_MAGIC: [u8; 4] = *b"SSF ";
/// SSF version used by KotOR.
const SSF_VERSION_V11: [u8; 4] = *b"V1.1";
/// Canonical sound-table offset used by KotOR writers.
const CANONICAL_SOUND_TABLE_OFFSET: u32 = 12;

/// Sound-slot identifiers for the SSF core table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SsfSoundSlot {
    /// Battle cry variant 1.
    BattleCry1 = 0,
    /// Battle cry variant 2.
    BattleCry2 = 1,
    /// Battle cry variant 3.
    BattleCry3 = 2,
    /// Battle cry variant 4.
    BattleCry4 = 3,
    /// Battle cry variant 5.
    BattleCry5 = 4,
    /// Battle cry variant 6.
    BattleCry6 = 5,
    /// Selection voice variant 1.
    Select1 = 6,
    /// Selection voice variant 2.
    Select2 = 7,
    /// Selection voice variant 3.
    Select3 = 8,
    /// Attack grunt variant 1.
    AttackGrunt1 = 9,
    /// Attack grunt variant 2.
    AttackGrunt2 = 10,
    /// Attack grunt variant 3.
    AttackGrunt3 = 11,
    /// Pain grunt variant 1.
    PainGrunt1 = 12,
    /// Pain grunt variant 2.
    PainGrunt2 = 13,
    /// Low-health warning.
    LowHealth = 14,
    /// Death sound.
    Dead = 15,
    /// Critical-hit sound.
    CriticalHit = 16,
    /// Target-immune reaction.
    TargetImmune = 17,
    /// Lay-mine action sound.
    LayMine = 18,
    /// Disarm-mine action sound.
    DisarmMine = 19,
    /// Begin-stealth action sound.
    BeginStealth = 20,
    /// Begin-search action sound.
    BeginSearch = 21,
    /// Begin-unlock action sound.
    BeginUnlock = 22,
    /// Unlock-failed reaction.
    UnlockFailed = 23,
    /// Unlock-success reaction.
    UnlockSuccess = 24,
    /// Separated-from-party reaction.
    SeparatedFromParty = 25,
    /// Rejoined-party reaction.
    RejoinedParty = 26,
    /// Poisoned reaction.
    Poisoned = 27,
}

impl SsfSoundSlot {
    /// Ordered list of all core SSF sound slots.
    pub const ALL: &'static [Self] = &[
        Self::BattleCry1,
        Self::BattleCry2,
        Self::BattleCry3,
        Self::BattleCry4,
        Self::BattleCry5,
        Self::BattleCry6,
        Self::Select1,
        Self::Select2,
        Self::Select3,
        Self::AttackGrunt1,
        Self::AttackGrunt2,
        Self::AttackGrunt3,
        Self::PainGrunt1,
        Self::PainGrunt2,
        Self::LowHealth,
        Self::Dead,
        Self::CriticalHit,
        Self::TargetImmune,
        Self::LayMine,
        Self::DisarmMine,
        Self::BeginStealth,
        Self::BeginSearch,
        Self::BeginUnlock,
        Self::UnlockFailed,
        Self::UnlockSuccess,
        Self::SeparatedFromParty,
        Self::RejoinedParty,
        Self::Poisoned,
    ];

    /// Returns the slot index inside the core table.
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// In-memory SSF container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ssf {
    /// Byte offset from file start to the core sound table.
    ///
    /// Most files use `12`.
    pub sound_table_offset: u32,
    /// Core sound table entries (`-1` means unset).
    pub sounds: [StrRef; SOUND_SLOT_COUNT],
    /// Trailing entries after the core table.
    ///
    /// KotOR/PyKotor typically write 12 entries set to `-1`.
    pub reserved_entries: Vec<StrRef>,
}

impl Default for Ssf {
    fn default() -> Self {
        Self {
            sound_table_offset: CANONICAL_SOUND_TABLE_OFFSET,
            sounds: [StrRef::invalid(); SOUND_SLOT_COUNT],
            reserved_entries: vec![StrRef::invalid(); CANONICAL_RESERVED_ENTRY_COUNT],
        }
    }
}

impl Ssf {
    /// Creates an empty SSF with canonical defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the StrRef for one sound slot.
    pub fn get(&self, slot: SsfSoundSlot) -> StrRef {
        self.sounds[slot.index()]
    }

    /// Sets the StrRef for one sound slot.
    pub fn set(&mut self, slot: SsfSoundSlot, strref: StrRef) {
        self.sounds[slot.index()] = strref;
    }

    /// Returns the raw StrRef value for one sound slot.
    pub fn get_raw(&self, slot: SsfSoundSlot) -> i32 {
        self.get(slot).raw()
    }

    /// Sets a raw StrRef value for one sound slot.
    pub fn set_raw(&mut self, slot: SsfSoundSlot, strref_raw: i32) {
        self.set(slot, StrRef::from_raw(strref_raw));
    }

    /// Resets all core slots to `-1`.
    pub fn reset(&mut self) {
        self.sounds.fill(StrRef::invalid());
    }
}

impl DecodeBinary for Ssf {
    type Error = SsfBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_ssf_from_bytes(bytes)
    }
}

impl EncodeBinary for Ssf {
    type Error = SsfBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_ssf_to_vec(self)
    }
}

/// Errors produced while parsing or serializing SSF binary data.
#[derive(Debug, Error)]
pub enum SsfBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is not `SSF `.
    #[error("invalid SSF magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid SSF version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid SSF header: {0}")]
    InvalidHeader(String),
    /// SSF content is structurally invalid.
    #[error("invalid SSF data: {0}")]
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
}

/// Reads an SSF file from a reader.
///
/// The stream is consumed from its current position.
pub fn read_ssf<R: Read>(reader: &mut R) -> Result<Ssf, SsfBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_ssf_from_bytes(&bytes)
}

/// Reads an SSF file directly from bytes.
pub fn read_ssf_from_bytes(bytes: &[u8]) -> Result<Ssf, SsfBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(SsfBinaryError::InvalidHeader(
            "file smaller than SSF header".into(),
        ));
    }

    let magic = read_fourcc(bytes, 0)?;
    if magic != SSF_MAGIC {
        return Err(SsfBinaryError::InvalidMagic(magic));
    }

    let version = read_fourcc(bytes, 4)?;
    if version != SSF_VERSION_V11 {
        return Err(SsfBinaryError::InvalidVersion(version));
    }

    let sound_table_offset = read_u32(bytes, 8)?;
    let sound_table_offset_usize =
        to_usize(sound_table_offset, "sound_table_offset").map_err(layout_to_header_error)?;
    if sound_table_offset_usize < FILE_HEADER_SIZE {
        return Err(SsfBinaryError::InvalidHeader(
            "sound table offset overlaps SSF header".into(),
        ));
    }

    let core_table_size = SOUND_SLOT_COUNT
        .checked_mul(SOUND_ENTRY_SIZE)
        .ok_or_else(|| SsfBinaryError::InvalidHeader("core table size overflow".into()))?;
    check_header_slice_in_bounds(
        bytes,
        sound_table_offset_usize,
        core_table_size,
        "sound table",
    )?;

    let mut sounds = [StrRef::invalid(); SOUND_SLOT_COUNT];
    for (index, slot) in sounds.iter_mut().enumerate() {
        let base = sound_table_offset_usize + index * SOUND_ENTRY_SIZE;
        let raw = read_u32(bytes, base)?;
        *slot = StrRef::from_raw(i32::from_le_bytes(raw.to_le_bytes()));
    }

    let tail_offset = sound_table_offset_usize
        .checked_add(core_table_size)
        .ok_or_else(|| SsfBinaryError::InvalidData("tail offset overflow".into()))?;
    let remaining = bytes.len().saturating_sub(tail_offset);
    if remaining % SOUND_ENTRY_SIZE != 0 {
        return Err(SsfBinaryError::InvalidData(
            "trailing table bytes are not aligned to 4-byte entries".into(),
        ));
    }

    let mut reserved_entries = Vec::with_capacity(remaining / SOUND_ENTRY_SIZE);
    for entry_index in 0..(remaining / SOUND_ENTRY_SIZE) {
        let base = tail_offset + entry_index * SOUND_ENTRY_SIZE;
        let raw = read_u32(bytes, base)?;
        reserved_entries.push(StrRef::from_raw(i32::from_le_bytes(raw.to_le_bytes())));
    }

    Ok(Ssf {
        sound_table_offset,
        sounds,
        reserved_entries,
    })
}

/// Writes an SSF file to a writer.
pub fn write_ssf<W: Write>(writer: &mut W, ssf: &Ssf) -> Result<(), SsfBinaryError> {
    let sound_table_offset =
        to_usize(ssf.sound_table_offset, "sound_table_offset").map_err(layout_to_header_error)?;
    if sound_table_offset < FILE_HEADER_SIZE {
        return Err(SsfBinaryError::InvalidHeader(
            "sound table offset overlaps SSF header".into(),
        ));
    }

    writer.write_all(&SSF_MAGIC)?;
    writer.write_all(&SSF_VERSION_V11)?;
    write_u32(writer, ssf.sound_table_offset)?;

    if sound_table_offset > FILE_HEADER_SIZE {
        writer.write_all(&vec![0_u8; sound_table_offset - FILE_HEADER_SIZE])?;
    }

    for strref in &ssf.sounds {
        writer.write_all(&u32::from_le_bytes(strref.raw().to_le_bytes()).to_le_bytes())?;
    }

    for strref in &ssf.reserved_entries {
        writer.write_all(&u32::from_le_bytes(strref.raw().to_le_bytes()).to_le_bytes())?;
    }

    Ok(())
}

/// Serializes an SSF file into bytes.
pub fn write_ssf_to_vec(ssf: &Ssf) -> Result<Vec<u8>, SsfBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_ssf(&mut cursor, ssf)?;
    Ok(cursor.into_inner())
}

fn check_header_slice_in_bounds(
    bytes: &[u8],
    offset: usize,
    size: usize,
    label: &str,
) -> Result<(), SsfBinaryError> {
    binary::check_slice_in_bounds(bytes, offset, size, label).map_err(layout_to_header_error)
}

fn to_usize(value: u32, field: &'static str) -> Result<usize, binary::BinaryLayoutError> {
    binary::checked_to_usize(value, field)
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], SsfBinaryError> {
    binary::read_fourcc(bytes, offset).map_err(layout_to_header_error)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, SsfBinaryError> {
    binary::read_u32(bytes, offset).map_err(layout_to_header_error)
}

fn write_u32<W: Write>(writer: &mut W, value: u32) -> Result<(), SsfBinaryError> {
    writer
        .write_all(&value.to_le_bytes())
        .map_err(SsfBinaryError::from)
}

fn layout_to_header_error(error: binary::BinaryLayoutError) -> SsfBinaryError {
    SsfBinaryError::InvalidHeader(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_SSF: &[u8] =
        include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/test.ssf");
    const PYKOTOR_ITHORIAN_SSF: &[u8] =
        include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/n_ithorian.ssf");
    const PYKOTOR_CORRUPTED_SSF: &[u8] =
        include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/test_corrupted.ssf");

    #[test]
    fn parses_pykotor_ssf_fixture() {
        let ssf = read_ssf_from_bytes(PYKOTOR_TEST_SSF).expect("fixture should parse");

        assert_eq!(ssf.sound_table_offset, 12);
        assert_eq!(ssf.sounds.len(), SOUND_SLOT_COUNT);
        assert_eq!(ssf.reserved_entries.len(), CANONICAL_RESERVED_ENTRY_COUNT);

        assert_eq!(ssf.get(SsfSoundSlot::BattleCry1), StrRef::from_raw(123075));
        assert_eq!(ssf.get(SsfSoundSlot::BattleCry6), StrRef::from_raw(123070));
        assert_eq!(ssf.get(SsfSoundSlot::Select1), StrRef::from_raw(123069));
        assert_eq!(ssf.get(SsfSoundSlot::Poisoned), StrRef::from_raw(123048));
        assert!(ssf.reserved_entries.iter().all(|entry| entry.is_invalid()));
    }

    #[test]
    fn parses_real_ssf_fixture() {
        let ssf = read_ssf_from_bytes(PYKOTOR_ITHORIAN_SSF).expect("fixture should parse");
        assert_eq!(ssf.sounds.len(), SOUND_SLOT_COUNT);
        assert_eq!(ssf.reserved_entries.len(), CANONICAL_RESERVED_ENTRY_COUNT);
    }

    #[test]
    fn roundtrip_synthetic_ssf() {
        let mut ssf = Ssf::new();
        ssf.set(SsfSoundSlot::BattleCry1, StrRef::from_raw(111));
        ssf.set(SsfSoundSlot::UnlockFailed, StrRef::from_raw(222));
        ssf.set(SsfSoundSlot::Poisoned, StrRef::invalid());
        ssf.reserved_entries = vec![
            StrRef::invalid(),
            StrRef::invalid(),
            StrRef::from_raw(999),
            StrRef::invalid(),
        ];

        let bytes = write_ssf_to_vec(&ssf).expect("write should succeed");
        let parsed = read_ssf_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, ssf);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_ssf() {
        let mut ssf = Ssf::new();
        ssf.set(SsfSoundSlot::Select1, StrRef::from_raw(42));
        ssf.set(SsfSoundSlot::CriticalHit, StrRef::from_raw(77));
        ssf.reserved_entries = vec![StrRef::invalid(); CANONICAL_RESERVED_ENTRY_COUNT];

        let first = write_ssf_to_vec(&ssf).expect("first write should succeed");
        let second = write_ssf_to_vec(&ssf).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_ssf_from_bytes(PYKOTOR_TEST_SSF).expect("fixture should parse");
        let bytes = write_ssf_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_ssf_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&SSF_VERSION_V11);

        let err = read_ssf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, SsfBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&SSF_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");

        let err = read_ssf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, SsfBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_ssf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, SsfBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_corrupted_fixture() {
        let err = read_ssf_from_bytes(PYKOTOR_CORRUPTED_SSF).expect_err("must fail");
        assert!(matches!(
            err,
            SsfBinaryError::InvalidHeader(_) | SsfBinaryError::InvalidData(_)
        ));
    }

    #[test]
    fn rejects_header_overlapping_sound_table_offset() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&SSF_MAGIC);
        bytes[4..8].copy_from_slice(&SSF_VERSION_V11);
        bytes[8..12].copy_from_slice(&8_u32.to_le_bytes());

        let err = read_ssf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, SsfBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn slot_order_is_stable() {
        assert_eq!(SsfSoundSlot::ALL.len(), SOUND_SLOT_COUNT);
        assert_eq!(SsfSoundSlot::ALL[0], SsfSoundSlot::BattleCry1);
        assert_eq!(SsfSoundSlot::ALL[27], SsfSoundSlot::Poisoned);
    }
}
