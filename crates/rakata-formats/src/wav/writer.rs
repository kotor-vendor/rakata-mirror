//! WAV binary writer.

use std::io::Write;

use super::{
    Wav, WavAudioFormat, WavError, WavType, WavWriteMode, WavWriteOptions, DATA_CHUNK_ID,
    FMT_CHUNK_ID, RIFF_MAGIC, SFX_HEADER_SIZE, SFX_MAGIC, VO_HEADER_SIZE, WAVE_MAGIC,
};

/// Writes WAV data to a writer using [`WavWriteMode::Game`].
///
/// # Errors
///
/// The same as [`write_wav_with_options`] under that mode.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, wav))
)]
pub fn write_wav<W: Write>(writer: &mut W, wav: &Wav) -> Result<(), WavError> {
    write_wav_with_options(writer, wav, WavWriteOptions::default())
}

/// Writes WAV data to a writer with explicit options.
///
/// # Errors
///
/// [`WavError::InvalidChunk`] when a derived header field overflows its
/// on-disk width: the data size, the byte rate from sample rate times block
/// align, the RIFF size, or the block align from channels times bytes per
/// sample. The payload is built before anything is written, so these leave
/// the writer untouched. [`WavError::Io`] when the writer fails.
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
///
/// # Errors
///
/// The same as [`write_wav_to_vec_with_options`] under that mode.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(wav)))]
pub fn write_wav_to_vec(wav: &Wav) -> Result<Vec<u8>, WavError> {
    write_wav_to_vec_with_options(wav, WavWriteOptions::default())
}

/// Serializes WAV data to a byte vector with explicit options.
///
/// # Errors
///
/// [`WavError::InvalidChunk`] on the terms [`write_wav_with_options`] gives.
/// The `Vec` target has no I/O to fail at.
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

fn build_clean_wave_payload(wav: &Wav) -> Result<Vec<u8>, WavError> {
    let data_size = u32::try_from(wav.data.len())
        .map_err(|_| WavError::InvalidChunk("audio payload exceeds 4GiB RIFF limit".into()))?;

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
                WavError::InvalidChunk("sample_rate * block_align overflows u32".into())
            })?
    };

    let fmt_chunk_size: u32 = 16;
    let riff_size = 4_u32
        .checked_add(8)
        .and_then(|value| value.checked_add(fmt_chunk_size))
        .and_then(|value| value.checked_add(8))
        .and_then(|value| value.checked_add(data_size))
        .ok_or_else(|| WavError::InvalidChunk("RIFF size overflows u32".into()))?;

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
    channels
        .checked_mul(bytes_per_sample)
        .ok_or_else(|| WavError::InvalidChunk("channels * bytes_per_sample overflows u16".into()))
}

fn obfuscate_for_game(clean_payload: &[u8], wav_type: WavType) -> Vec<u8> {
    // TODO(wav-decode): Keep codec-level decode/resample helpers out of this container module;
    // add optional PCM/ADPCM decoding in higher-level playback/tooling APIs.
    match wav_type {
        WavType::Standard => clean_payload.to_vec(),
        WavType::Sfx => {
            // Deliberately asymmetric with the reader, which does not
            // require this prefix because the engine does not either. It is
            // emitted anyway: every retail SFX carries it, so writing it
            // keeps this output comparable with shipped files, and other
            // tools do key on it even though the game does not.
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
