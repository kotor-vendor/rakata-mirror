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

mod reader;
mod writer;

pub use reader::{read_ssf, read_ssf_from_bytes};
pub use writer::{write_ssf, write_ssf_to_vec};

use thiserror::Error;

use rakata_core::StrRef;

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
    #[allow(clippy::as_conversions)] // Enum discriminant (0..=27) always fits in usize.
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

impl From<binary::BinaryLayoutError> for SsfBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}
