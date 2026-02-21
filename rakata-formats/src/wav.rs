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
//! ## Format Layout
//! ```text
//! Standard WAVE:
//! +------------------------------+ 0x0000
//! | "RIFF" + size + "WAVE"       |
//! +------------------------------+
//! | Chunks ("fmt ", "data", ...) |
//! +------------------------------+
//!
//! KotOR SFX wrapper:
//! +------------------------------+ 0x0000
//! | 470-byte SFX header          |
//! | starts with FF F3 60 C4      |
//! +------------------------------+ 0x01DA
//! | Standard RIFF/WAVE payload   |
//! +------------------------------+
//!
//! MP3-in-WAV wrapper:
//! +------------------------------+ 0x0000
//! | 58-byte wrapper              |
//! | starts with "RIFF", size=50  |
//! +------------------------------+ 0x003A
//! | Raw MP3 payload              |
//! +------------------------------+
//! ```

use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::io::{Read, Write};
use thiserror::Error;

use crate::binary::{self, DecodeBinary, EncodeBinary};

pub mod adpcm;
pub mod pcm;

const RIFF_MAGIC: [u8; 4] = *b"RIFF";
const WAVE_MAGIC: [u8; 4] = *b"WAVE";
const FMT_CHUNK_ID: [u8; 4] = *b"fmt ";
const DATA_CHUNK_ID: [u8; 4] = *b"data";
const SFX_MAGIC: [u8; 4] = [0xFF, 0xF3, 0x60, 0xC4];
const SFX_HEADER_SIZE: usize = 470;
const VO_HEADER_SIZE: usize = 20;
const MP3_IN_WAV_RIFF_SIZE: u32 = 50;
const MP3_IN_WAV_HEADER_SIZE: usize = 58;
const DEFAULT_MP3_CHANNELS: u16 = 2;
const DEFAULT_MP3_SAMPLE_RATE: u32 = 44_100;
const DEFAULT_MP3_BITS_PER_SAMPLE: u16 = 16;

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
    /// No KotOR wrapper — plain RIFF/WAVE payload written and read as-is.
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

/// Reads WAV data from a reader.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_wav<R: Read>(reader: &mut R) -> Result<Wav, WavError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_wav_from_bytes(&bytes)
}

/// Reads WAV data from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_wav_from_bytes(bytes: &[u8]) -> Result<Wav, WavError> {
    let (kind, skip_size) = detect_wrapper(bytes);
    if skip_size > bytes.len() {
        return Err(WavError::InvalidHeader(format!(
            "wrapper skip offset {skip_size} exceeds file length {}",
            bytes.len()
        )));
    }

    let payload = &bytes[skip_size..];
    let wav_type = match kind {
        WavWrapperKind::SfxHeader => WavType::Sfx,
        WavWrapperKind::Standard => WavType::Standard,
        _ => WavType::Vo, // VoHeader and Mp3InWav both use the Vo wrapper on write
    };

    if kind == WavWrapperKind::Mp3InWav {
        return Ok(Wav::new_mp3(wav_type, payload.to_vec()));
    }

    parse_wave_payload(payload, wav_type)
}

/// Writes WAV data to a writer using [`WavWriteMode::Game`].
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, wav))
)]
pub fn write_wav<W: Write>(writer: &mut W, wav: &Wav) -> Result<(), WavError> {
    write_wav_with_options(writer, wav, WavWriteOptions::default())
}

/// Writes WAV data to a writer with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, wav, options))
)]
pub fn write_wav_with_options<W: Write>(
    writer: &mut W,
    wav: &Wav,
    options: WavWriteOptions,
) -> Result<(), WavError> {
    let clean_payload = match wav.audio_format {
        WavAudioFormat::Wave => build_clean_wave_payload(wav)?,
        WavAudioFormat::Mp3 => wav.data.clone(),
    };

    let out = match options.mode {
        WavWriteMode::Clean => clean_payload,
        WavWriteMode::Game => obfuscate_for_game(&clean_payload, wav.wav_type),
    };
    writer.write_all(&out)?;
    Ok(())
}

/// Serializes WAV data to a byte vector using [`WavWriteMode::Game`].
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(wav)))]
pub fn write_wav_to_vec(wav: &Wav) -> Result<Vec<u8>, WavError> {
    write_wav_to_vec_with_options(wav, WavWriteOptions::default())
}

/// Serializes WAV data to a byte vector with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(wav, options))
)]
pub fn write_wav_to_vec_with_options(
    wav: &Wav,
    options: WavWriteOptions,
) -> Result<Vec<u8>, WavError> {
    let mut out = Vec::new();
    write_wav_with_options(&mut out, wav, options)?;
    Ok(out)
}

fn detect_wrapper(bytes: &[u8]) -> (WavWrapperKind, usize) {
    if bytes.len() < 12 {
        return (WavWrapperKind::Standard, 0);
    }

    if bytes.starts_with(&SFX_MAGIC) {
        return (WavWrapperKind::SfxHeader, SFX_HEADER_SIZE);
    }

    if bytes.starts_with(&RIFF_MAGIC) {
        if bytes.len() >= VO_HEADER_SIZE + 4
            && bytes[VO_HEADER_SIZE..VO_HEADER_SIZE + 4] == RIFF_MAGIC
        {
            return (WavWrapperKind::VoHeader, VO_HEADER_SIZE);
        }

        if let Ok(riff_size) = binary::read_u32(bytes, 4) {
            if riff_size == MP3_IN_WAV_RIFF_SIZE {
                return (WavWrapperKind::Mp3InWav, MP3_IN_WAV_HEADER_SIZE);
            }
        }
    }

    (WavWrapperKind::Standard, 0)
}

fn parse_wave_payload(bytes: &[u8], wav_type: WavType) -> Result<Wav, WavError> {
    if bytes.len() < 12 {
        return Err(WavError::InvalidHeader(
            "WAVE payload shorter than 12-byte RIFF header".to_string(),
        ));
    }
    if !bytes.starts_with(&RIFF_MAGIC) {
        return Err(WavError::InvalidHeader(
            "missing RIFF magic after wrapper normalization".to_string(),
        ));
    }
    if bytes[8..12] != WAVE_MAGIC {
        return Err(WavError::InvalidHeader(
            "missing WAVE magic in RIFF header".to_string(),
        ));
    }

    let mut cursor = 12usize;
    let mut fmt_fields: Option<(WavEncodingCode, u16, u32, u32, u16, u16)> = None;
    let mut data_chunk: Option<Vec<u8>> = None;

    while cursor + 8 <= bytes.len() {
        let chunk_id = [
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ];
        let chunk_size_u32 = binary::read_u32(bytes, cursor + 4).map_err(|_| {
            WavError::InvalidChunk(format!(
                "unable to read chunk size at offset {}",
                cursor + 4
            ))
        })?;
        let chunk_size = usize::try_from(chunk_size_u32).map_err(|_| {
            WavError::InvalidChunk(format!("chunk size {chunk_size_u32} does not fit in usize"))
        })?;
        cursor += 8;

        let chunk_end = cursor.checked_add(chunk_size).ok_or_else(|| {
            WavError::InvalidChunk(format!("chunk size overflow at chunk offset {cursor}"))
        })?;
        if chunk_end > bytes.len() {
            return Err(WavError::InvalidChunk(format!(
                "chunk at offset {} exceeds file bounds",
                cursor - 8
            )));
        }
        let chunk_data = &bytes[cursor..chunk_end];

        if chunk_id == FMT_CHUNK_ID {
            if chunk_data.len() < 16 {
                return Err(WavError::InvalidChunk(
                    "`fmt ` chunk shorter than 16 bytes".to_string(),
                ));
            }

            let encoding =
                WavEncodingCode::from_raw(u16::from_le_bytes([chunk_data[0], chunk_data[1]]));
            let channels = u16::from_le_bytes([chunk_data[2], chunk_data[3]]);
            let sample_rate =
                u32::from_le_bytes([chunk_data[4], chunk_data[5], chunk_data[6], chunk_data[7]]);
            let bytes_per_sec =
                u32::from_le_bytes([chunk_data[8], chunk_data[9], chunk_data[10], chunk_data[11]]);
            let block_align = u16::from_le_bytes([chunk_data[12], chunk_data[13]]);
            let bits_per_sample = u16::from_le_bytes([chunk_data[14], chunk_data[15]]);
            fmt_fields = Some((
                encoding,
                channels,
                sample_rate,
                bytes_per_sec,
                block_align,
                bits_per_sample,
            ));
        } else if chunk_id == DATA_CHUNK_ID {
            data_chunk = Some(chunk_data.to_vec());
            break;
        }

        cursor = chunk_end;
        if chunk_size % 2 == 1 && cursor < bytes.len() {
            cursor += 1;
        }
    }

    let (encoding, channels, sample_rate, bytes_per_sec, block_align, bits_per_sample) = fmt_fields
        .ok_or_else(|| WavError::InvalidChunk("missing required `fmt ` chunk".to_string()))?;
    let data = data_chunk
        .ok_or_else(|| WavError::InvalidChunk("missing required `data` chunk".to_string()))?;

    Ok(Wav::new_wave(
        wav_type,
        WavWaveMetadata {
            encoding,
            channels,
            sample_rate,
            bytes_per_sec,
            block_align,
            bits_per_sample,
        },
        data,
    ))
}

fn build_clean_wave_payload(wav: &Wav) -> Result<Vec<u8>, WavError> {
    let data_size = u32::try_from(wav.data.len())
        .map_err(|_| WavError::InvalidChunk("audio payload exceeds 4GiB RIFF limit".to_string()))?;

    let block_align = if wav.block_align != 0 {
        wav.block_align
    } else {
        default_block_align(wav.channels, wav.bits_per_sample)?
    };
    let bytes_per_sec = if wav.bytes_per_sec != 0 {
        wav.bytes_per_sec
    } else {
        wav.sample_rate
            .checked_mul(u32::from(block_align))
            .ok_or_else(|| {
                WavError::InvalidChunk("sample_rate * block_align overflows u32".to_string())
            })?
    };

    let fmt_chunk_size: u32 = 16;
    let riff_size = 4_u32
        .checked_add(8)
        .and_then(|value| value.checked_add(fmt_chunk_size))
        .and_then(|value| value.checked_add(8))
        .and_then(|value| value.checked_add(data_size))
        .ok_or_else(|| WavError::InvalidChunk("RIFF size overflows u32".to_string()))?;

    let mut out = Vec::with_capacity(
        usize::try_from(8_u64 + u64::from(riff_size))
            .unwrap_or(0)
            .max(usize::from(44_u16)),
    );
    out.extend_from_slice(&RIFF_MAGIC);
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&WAVE_MAGIC);
    out.extend_from_slice(&FMT_CHUNK_ID);
    out.extend_from_slice(&fmt_chunk_size.to_le_bytes());
    out.extend_from_slice(&wav.encoding.raw().to_le_bytes());
    out.extend_from_slice(&wav.channels.to_le_bytes());
    out.extend_from_slice(&wav.sample_rate.to_le_bytes());
    out.extend_from_slice(&bytes_per_sec.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&wav.bits_per_sample.to_le_bytes());
    out.extend_from_slice(&DATA_CHUNK_ID);
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&wav.data);

    Ok(out)
}

fn default_block_align(channels: u16, bits_per_sample: u16) -> Result<u16, WavError> {
    let bytes_per_sample = bits_per_sample / 8;
    channels.checked_mul(bytes_per_sample).ok_or_else(|| {
        WavError::InvalidChunk("channels * bytes_per_sample overflows u16".to_string())
    })
}

fn obfuscate_for_game(clean_payload: &[u8], wav_type: WavType) -> Vec<u8> {
    // TODO(wav-decode): Keep codec-level decode/resample helpers out of this container module;
    // add optional PCM/ADPCM decoding in higher-level playback/tooling APIs.
    match wav_type {
        WavType::Standard => clean_payload.to_vec(),
        WavType::Sfx => {
            let mut out = Vec::with_capacity(SFX_HEADER_SIZE + clean_payload.len());
            out.resize(SFX_HEADER_SIZE, 0);
            out[0..4].copy_from_slice(&SFX_MAGIC);
            out.extend_from_slice(clean_payload);
            out
        }
        WavType::Vo => {
            let mut out = Vec::with_capacity(VO_HEADER_SIZE + clean_payload.len());
            out.resize(VO_HEADER_SIZE, 0);
            out[0..4].copy_from_slice(&RIFF_MAGIC);
            out.extend_from_slice(clean_payload);
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wave() -> Wav {
        Wav::new_wave(
            WavType::Vo,
            WavWaveMetadata {
                encoding: WavEncodingCode::from(WavEncoding::Pcm),
                channels: 1,
                sample_rate: 22_050,
                bytes_per_sec: 44_100,
                block_align: 2,
                bits_per_sample: 16,
            },
            vec![1, 2, 3, 4, 5, 6],
        )
    }

    #[test]
    fn roundtrip_clean_wave_payload() {
        let wav = sample_wave();
        let bytes = write_wav_to_vec_with_options(
            &wav,
            WavWriteOptions {
                mode: WavWriteMode::Clean,
            },
        )
        .expect("write clean WAV");
        let parsed = read_wav_from_bytes(&bytes).expect("read clean WAV");

        assert_eq!(parsed.audio_format, WavAudioFormat::Wave);
        assert_eq!(parsed.encoding.known(), Some(WavEncoding::Pcm));
        assert_eq!(parsed.channels, 1);
        assert_eq!(parsed.sample_rate, 22_050);
        assert_eq!(parsed.data, wav.data);
        // Clean-mode write produces a plain RIFF file; reading it back gives WavType::Standard.
        assert_eq!(parsed.wav_type, WavType::Standard);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_wave() {
        let wav = sample_wave();
        let first = write_wav_to_vec(&wav).expect("first write should succeed");
        let second = write_wav_to_vec(&wav).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn roundtrip_game_sfx_wrapper() {
        let mut wav = sample_wave();
        wav.wav_type = WavType::Sfx;

        let bytes = write_wav_to_vec(&wav).expect("write game WAV");
        assert!(bytes.starts_with(&SFX_MAGIC));

        let parsed = read_wav_from_bytes(&bytes).expect("read SFX WAV");
        assert_eq!(parsed.wav_type, WavType::Sfx);
        assert_eq!(parsed.audio_format, WavAudioFormat::Wave);
        assert_eq!(parsed.data, wav.data);
    }

    #[test]
    fn roundtrip_game_vo_wrapper() {
        let wav = sample_wave();
        let bytes = write_wav_to_vec(&wav).expect("write game WAV");
        assert!(bytes.starts_with(&RIFF_MAGIC));
        assert_eq!(&bytes[VO_HEADER_SIZE..VO_HEADER_SIZE + 4], &RIFF_MAGIC);

        let parsed = read_wav_from_bytes(&bytes).expect("read VO WAV");
        assert_eq!(parsed.wav_type, WavType::Vo);
        assert_eq!(parsed.audio_format, WavAudioFormat::Wave);
        assert_eq!(parsed.data, wav.data);
    }

    #[test]
    fn detects_and_unwraps_mp3_in_wav() {
        let mp3_payload = vec![0x49, 0x44, 0x33, 0x04, 0x00];
        let mut wrapped = vec![0_u8; MP3_IN_WAV_HEADER_SIZE];
        wrapped[0..4].copy_from_slice(&RIFF_MAGIC);
        wrapped[4..8].copy_from_slice(&MP3_IN_WAV_RIFF_SIZE.to_le_bytes());
        wrapped[8..12].copy_from_slice(&WAVE_MAGIC);
        wrapped.extend_from_slice(&mp3_payload);

        let parsed = read_wav_from_bytes(&wrapped).expect("read MP3-in-WAV");
        assert_eq!(parsed.wav_type, WavType::Vo);
        assert_eq!(parsed.audio_format, WavAudioFormat::Mp3);
        assert_eq!(parsed.encoding.known(), Some(WavEncoding::Mp3));
        assert_eq!(parsed.data, mp3_payload);
    }

    #[test]
    fn clean_mode_mp3_writes_raw_payload() {
        let wav = Wav::new_mp3(WavType::Vo, vec![0x01, 0x02, 0x03]);
        let bytes = write_wav_to_vec_with_options(
            &wav,
            WavWriteOptions {
                mode: WavWriteMode::Clean,
            },
        )
        .expect("write clean MP3");
        assert_eq!(bytes, vec![0x01, 0x02, 0x03]);
    }

    #[test]
    fn rejects_non_riff_wave_payload() {
        let err = read_wav_from_bytes(b"not-riff").expect_err("must fail");
        assert!(matches!(err, WavError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let err = read_wav_from_bytes(&RIFF_MAGIC).expect_err("must fail");
        assert!(matches!(err, WavError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_missing_fmt_chunk() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&RIFF_MAGIC);
        bytes.extend_from_slice(&(12_u32 + 8 + 4).to_le_bytes());
        bytes.extend_from_slice(&WAVE_MAGIC);
        bytes.extend_from_slice(&DATA_CHUNK_ID);
        bytes.extend_from_slice(&(4_u32).to_le_bytes());
        bytes.extend_from_slice(&[0, 1, 2, 3]);

        let err = read_wav_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, WavError::InvalidChunk(_)));
    }

    #[test]
    fn rejects_truncated_chunk_payload() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&RIFF_MAGIC);
        bytes.extend_from_slice(&(12_u32 + 8 + 16).to_le_bytes());
        bytes.extend_from_slice(&WAVE_MAGIC);
        bytes.extend_from_slice(&FMT_CHUNK_ID);
        bytes.extend_from_slice(&(16_u32).to_le_bytes());
        bytes.extend_from_slice(&[1, 0, 1, 0]); // truncated fmt chunk

        let err = read_wav_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, WavError::InvalidChunk(_)));
    }

    #[test]
    fn decode_encode_traits_roundtrip() {
        let mut wav = sample_wave();
        wav.wav_type = WavType::Sfx;

        let bytes = wav.encode_binary().expect("encode");
        let decoded = Wav::decode_binary(&bytes).expect("decode");

        assert_eq!(decoded.wav_type, WavType::Sfx);
        assert_eq!(decoded.audio_format, WavAudioFormat::Wave);
        assert_eq!(decoded.data, wav.data);
    }
}
