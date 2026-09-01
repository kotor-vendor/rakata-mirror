//! PCM decoding helpers for WAV data.
//!
//! This module provides utilities to decode raw PCM sample data from
//! [`super::Wav`] payloads into normalized floating-point samples.

use super::{Wav, WavEncoding};
use thiserror::Error;

/// Errors that can occur during PCM decoding.
#[derive(Debug, Error)]
pub enum PcmError {
    /// The WAV data is not in a supported PCM format.
    #[error("unsupported encoding: {0:?}")]
    UnsupportedEncoding(Option<WavEncoding>),

    /// The bit depth is not supported for the given encoding.
    #[error("unsupported bit depth: {0}")]
    UnsupportedBitDepth(u16),

    /// The data length is not aligned with the block size.
    #[error("data length {0} is not a multiple of block alignment {1}")]
    MisalignedData(usize, usize),
}

/// Decodes the audio data into a vector of normalized `f32` samples.
///
/// Samples are interleaved (e.g., L, R, L, R for stereo).
/// Normalized samples are in the range `[-1.0, 1.0]`.
///
/// # Errors
///
/// [`PcmError::UnsupportedEncoding`] when the `fmt` chunk does not declare
/// plain PCM, [`PcmError::UnsupportedBitDepth`] for a width this decoder has
/// no conversion for, and [`PcmError::MisalignedData`] when the data length is
/// not a whole number of samples.
pub fn decode_pcm_as_float(wav: &Wav) -> Result<Vec<f32>, PcmError> {
    let encoding = wav.encoding.known();

    if encoding != Some(WavEncoding::Pcm) {
        return Err(PcmError::UnsupportedEncoding(encoding));
    }

    let channels = usize::from(wav.channels);
    if channels == 0 {
        return Ok(Vec::new());
    }

    let bits = wav.bits_per_sample;
    let bytes_per_sample = usize::from(bits / 8);
    let block_align = channels * bytes_per_sample;

    if !wav.data.len().is_multiple_of(block_align) {
        return Err(PcmError::MisalignedData(wav.data.len(), block_align));
    }

    let num_samples = wav.data.len() / bytes_per_sample;
    let mut samples = Vec::with_capacity(num_samples);

    match bits {
        8 => {
            // 8-bit PCM is unsigned: 0..255, silence at 128.
            // Range: [0, 255] -> [-1.0, 1.0]
            for &byte in &wav.data {
                let sample = (f32::from(byte) - 128.0) / 128.0;
                samples.push(sample);
            }
        }
        16 => {
            // 16-bit PCM is signed little-endian: -32768..32767.
            // Range: [-32768, 32767] -> [-1.0, 1.0]
            for chunk in wav.data.chunks_exact(2) {
                let sample_i16 = i16::from_le_bytes([chunk[0], chunk[1]]);
                let sample = f32::from(sample_i16) / 32768.0;
                samples.push(sample);
            }
        }
        _ => return Err(PcmError::UnsupportedBitDepth(bits)),
    }

    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::{WavEncodingCode, WavType, WavWaveMetadata};

    fn make_wav(bits: u16, data: Vec<u8>) -> Wav {
        Wav::new_wave(
            WavType::Vo,
            WavWaveMetadata {
                encoding: WavEncodingCode::from(WavEncoding::Pcm),
                channels: 1,
                sample_rate: 44100,
                bytes_per_sec: 44100 * (u32::from(bits) / 8),
                block_align: bits / 8,
                bits_per_sample: bits,
            },
            data,
        )
    }

    #[test]
    fn test_decode_8bit_pcm() {
        // 128 is silence (0.0), 0 is -1.0, 255 is approx 1.0
        let data = vec![128, 0, 255];
        let wav = make_wav(8, data);
        let samples = decode_pcm_as_float(&wav).unwrap();

        assert_eq!(samples.len(), 3);
        assert!((samples[0] - 0.0).abs() < 1e-5);
        assert!((samples[1] - -1.0).abs() < 1e-5);
        assert!((samples[2] - 0.9921875).abs() < 1e-5);
    }

    #[test]
    fn test_decode_16bit_pcm() {
        // 0 is silence, i16::MIN is -1.0, i16::MAX is approx 1.0
        let data = vec![
            0x00, 0x00, // 0
            0x00, 0x80, // -32768 (i16::MIN)
            0xFF, 0x7F, // 32767 (i16::MAX)
        ];
        let wav = make_wav(16, data);
        let samples = decode_pcm_as_float(&wav).unwrap();

        assert_eq!(samples.len(), 3);
        assert!((samples[0] - 0.0).abs() < 1e-5);
        assert!((samples[1] - -1.0).abs() < 1e-5);
        assert!((samples[2] - 0.9999695).abs() < 1e-5);
    }

    #[test]
    fn test_unsupported_encoding() {
        let mut wav = make_wav(16, vec![]);
        wav.encoding = WavEncodingCode::from(WavEncoding::Mp3); // Not PCM
        let err = decode_pcm_as_float(&wav).unwrap_err();
        assert!(matches!(err, PcmError::UnsupportedEncoding(_)));
    }
}
