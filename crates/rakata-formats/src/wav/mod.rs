//! WAV reader and writer with KotOR obfuscation handling.
//!
//! KotOR uses multiple wrappers around audio payloads:
//! - standard RIFF/WAVE files,
//! - SFX files with a 470-byte prefix header,
//! - MP3-in-WAV wrappers (58-byte prefix followed by raw MP3 data).
//!
//! This module implements container-level parsing/serialization only. It does
//! not decode PCM/ADPCM sample streams.
//!
//! ## Telling the three apart
//!
//! A `.wav` here is one of three things wearing the same extension, and the
//! discriminators are not alike. An SFX file is caught by magic: it has no
//! `RIFF` at the start, just the fixed prefix `FF F3 60 C4`, with the real
//! payload 470 bytes in.
//!
//! The MP3 wrapper is the one to be careful with, because it *does* start with
//! `RIFF` and passes a naive signature check. What exposes it is arithmetic:
//! its header declares a RIFF size of 50, so `riff_size + 8` lands at byte 58
//! with the rest of the file beyond it. Trusting the tag and stopping there
//! yields 58 bytes of wrapper and treats the actual audio as padding.
//!
//! Byte-level offsets for all three live in `docs/src/formats/audio/wav.md`,
//! with the engine's own dispatch sequence.

pub mod adpcm;
pub mod pcm;
mod reader;
mod writer;

pub use reader::{read_wav, read_wav_from_bytes};
pub use writer::{
    write_wav, write_wav_to_vec, write_wav_to_vec_with_options, write_wav_with_options,
};

use num_enum::{IntoPrimitive, TryFromPrimitive};
use thiserror::Error;

use crate::binary::{self, DecodeBinary, EncodeBinary};

pub(super) const RIFF_MAGIC: [u8; 4] = *b"RIFF";
pub(super) const WAVE_MAGIC: [u8; 4] = *b"WAVE";
pub(super) const FMT_CHUNK_ID: [u8; 4] = *b"fmt ";
pub(super) const DATA_CHUNK_ID: [u8; 4] = *b"data";
/// The four bytes every retail SFX wrapper opens with.
///
/// Write-side only. The engine never tests for this constant -- it appears
/// nowhere in the executable -- and detects a wrapped file positionally
/// instead, so the reader must not gate on it. See
/// `docs/src/formats/audio/wav.md`.
pub(super) const SFX_MAGIC: [u8; 4] = [0xFF, 0xF3, 0x60, 0xC4];
pub(super) const SFX_HEADER_SIZE: usize = 470;
pub(super) const VO_HEADER_SIZE: usize = 20;
pub(super) const MP3_IN_WAV_RIFF_SIZE: u32 = 50;
pub(super) const MP3_IN_WAV_HEADER_SIZE: usize = 58;
pub(super) const DEFAULT_MP3_CHANNELS: u16 = 2;
pub(super) const DEFAULT_MP3_SAMPLE_RATE: u32 = 44_100;
pub(super) const DEFAULT_MP3_BITS_PER_SAMPLE: u16 = 16;

/// WAV wrapper variant detected in source bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WavWrapperKind {
    /// Standard RIFF/WAVE payload with no KotOR prefix.
    Standard,
    /// KotOR SFX-prefixed wrapper (470-byte prefix).
    SfxHeader,
    /// KotOR VO-prefixed wrapper (20-byte prefix).
    VoHeader,
    /// MP3-in-WAV wrapper (58-byte prefix and raw MP3 payload).
    Mp3InWav,
}

/// KotOR-facing wrapper type used when writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WavType {
    /// No KotOR wrapper -- plain RIFF/WAVE payload written and read as-is.
    Standard,
    /// Voice-over style wrapper (20-byte prefix starting with `RIFF`).
    Vo,
    /// Sound-effect style wrapper (470-byte prefix starting with `FF F3 60 C4`).
    Sfx,
}

/// Audio payload format represented by [`Wav`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WavAudioFormat {
    /// Standard RIFF/WAVE payload.
    Wave,
    /// Raw MP3 payload bytes.
    Mp3,
}

/// Known WAVE encoding tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, IntoPrimitive, TryFromPrimitive)]
#[repr(u16)]
pub enum WavEncoding {
    /// Linear PCM.
    Pcm = 0x0001,
    /// Microsoft ADPCM.
    MsAdpcm = 0x0002,
    /// A-Law companded PCM.
    ALaw = 0x0006,
    /// Mu-Law companded PCM.
    MuLaw = 0x0007,
    /// IMA ADPCM (DVI ADPCM).
    ImaAdpcm = 0x0011,
    /// MPEG Layer 3 payload tag.
    Mp3 = 0x0055,
}

/// Lossless WAVE encoding tag wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WavEncodingCode(u16);

impl WavEncodingCode {
    /// Creates an encoding code from a raw on-disk tag value.
    pub const fn from_raw(raw: u16) -> Self {
        Self(raw)
    }

    /// Returns the raw encoding tag value.
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Returns the known encoding tag when available.
    pub fn known(self) -> Option<WavEncoding> {
        WavEncoding::try_from(self.0).ok()
    }
}

impl From<WavEncoding> for WavEncodingCode {
    fn from(value: WavEncoding) -> Self {
        Self(u16::from(value))
    }
}

/// In-memory WAV payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wav {
    /// Wrapper mode used when writing game-facing bytes.
    pub wav_type: WavType,
    /// Audio payload kind.
    pub audio_format: WavAudioFormat,
    /// WAVE encoding tag (lossless raw value).
    pub encoding: WavEncodingCode,
    /// Channel count.
    pub channels: u16,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Byte rate from `fmt` chunk.
    pub bytes_per_sec: u32,
    /// Block alignment from `fmt` chunk.
    pub block_align: u16,
    /// Bits per sample from `fmt` chunk.
    pub bits_per_sample: u16,
    /// Audio payload bytes (PCM/ADPCM/MP3 data).
    pub data: Vec<u8>,
}

/// Metadata fields for WAVE-format payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WavWaveMetadata {
    /// WAVE encoding tag (lossless raw value).
    pub encoding: WavEncodingCode,
    /// Channel count.
    pub channels: u16,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Byte rate from `fmt` chunk.
    pub bytes_per_sec: u32,
    /// Block alignment from `fmt` chunk.
    pub block_align: u16,
    /// Bits per sample from `fmt` chunk.
    pub bits_per_sample: u16,
}

impl Wav {
    /// Creates a WAVE-format container payload.
    pub fn new_wave(wav_type: WavType, metadata: WavWaveMetadata, data: Vec<u8>) -> Self {
        Self {
            wav_type,
            audio_format: WavAudioFormat::Wave,
            encoding: metadata.encoding,
            channels: metadata.channels,
            sample_rate: metadata.sample_rate,
            bytes_per_sec: metadata.bytes_per_sec,
            block_align: metadata.block_align,
            bits_per_sample: metadata.bits_per_sample,
            data,
        }
    }

    /// Creates an MP3 payload container with canonical metadata defaults.
    pub fn new_mp3(wav_type: WavType, data: Vec<u8>) -> Self {
        Self {
            wav_type,
            audio_format: WavAudioFormat::Mp3,
            encoding: WavEncodingCode::from(WavEncoding::Mp3),
            channels: DEFAULT_MP3_CHANNELS,
            sample_rate: DEFAULT_MP3_SAMPLE_RATE,
            bytes_per_sec: 0,
            block_align: 0,
            bits_per_sample: DEFAULT_MP3_BITS_PER_SAMPLE,
            data,
        }
    }
}

impl DecodeBinary for Wav {
    type Error = WavError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_wav_from_bytes(bytes)
    }
}

impl EncodeBinary for Wav {
    type Error = WavError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_wav_to_vec(self)
    }
}

/// WAV write target mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WavWriteMode {
    /// Emit KotOR game-facing wrapper style based on [`Wav::wav_type`].
    #[default]
    Game,
    /// Emit clean playable bytes (plain RIFF/WAVE or raw MP3 bytes).
    Clean,
}

/// WAV writer options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WavWriteOptions {
    /// Output mode.
    pub mode: WavWriteMode,
}

/// WAV parse/write errors.
#[derive(Debug, Error)]
pub enum WavError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header-level validation failure.
    #[error("invalid WAV header: {0}")]
    InvalidHeader(String),
    /// RIFF chunk-level validation failure.
    #[error("invalid WAV chunk: {0}")]
    InvalidChunk(String),
}
