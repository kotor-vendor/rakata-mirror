//! ADPCM decoding helpers for WAV data.
//!
//! This module provides utilities to decode ADPCM sample data from
//! [`super::Wav`] payloads into normalized floating-point samples.
//!
//! Supported formats:
//! - MS ADPCM (0x0002)
//! - IMA ADPCM (0x0011)

use super::{Wav, WavEncoding};
use thiserror::Error;

/// Errors that can occur during ADPCM decoding.
#[derive(Debug, Error)]
pub enum AdpcmError {
    /// The WAV data is not in a supported ADPCM format.
    #[error("unsupported encoding: {0:?}")]
    UnsupportedEncoding(Option<WavEncoding>),

    /// The block alignment is invalid or zero.
    #[error("invalid block align: {0}")]
    InvalidBlockAlign(u16),

    /// A required coefficient table is missing or invalid.
    #[error("invalid or missing coefficient table")]
    InvalidCoefficients,

    /// The data length is insufficient for the declared block structure.
    #[error("unexpected end of data")]
    UnexpectedEof,
}

/// Decodes the audio data into a vector of normalized `f32` samples.
///
/// Samples are interleaved (e.g., L, R, L, R for stereo).
/// Normalized samples are in the range `[-1.0, 1.0]`.
pub fn decode_adpcm_as_float(wav: &Wav) -> Result<Vec<f32>, AdpcmError> {
    let encoding = wav.encoding.known();

    match encoding {
        Some(WavEncoding::MsAdpcm) => decode_ms_adpcm(wav),
        Some(WavEncoding::ImaAdpcm) => decode_ima_adpcm(wav),
        _ => Err(AdpcmError::UnsupportedEncoding(encoding)),
    }
}

// ============================================================================
// MS ADPCM Implementation
// ============================================================================

fn decode_ms_adpcm(wav: &Wav) -> Result<Vec<f32>, AdpcmError> {
    let channels = wav.channels as usize;
    let block_align = wav.block_align as usize;

    if block_align == 0 {
        return Err(AdpcmError::InvalidBlockAlign(0));
    }

    // Parse coefficients from the extra data in the 'fmt ' chunk.
    // However, the `Wav` struct currently parses basic fields.
    // The `fmt` chunk extra bytes (where coefficients live) are NOT stored in `Wav`.
    //
    // TODO: The `Wav` struct needs to be updated to store extra `fmt` bytes
    // to support MS ADPCM coefficient tables properly.
    //
    // For now, we will use the standard default MS ADPCM coefficients if available,
    // or fail if we can't get them.
    //
    // Since we don't have access to the extra fmt bytes in the current `Wav` struct,
    // we cannot fully implement generic MS ADPCM decoding that relies on custom coefficients.
    // Standard MS ADPCM usually has 7 standard coefficients.

    let standard_coeffs = [
        (256, 0),
        (512, -256),
        (0, 0),
        (192, 64),
        (240, 0),
        (460, -208),
        (392, -232),
    ];

    // For robust implementation, we really need those extra bytes.
    // But assuming standard coefficients for now to unblock:

    let num_blocks = wav.data.len() / block_align;
    let samples_per_block = ms_adpcm_samples_per_block(channels, block_align)?;
    let mut output = Vec::with_capacity(num_blocks * samples_per_block * channels);

    for block_idx in 0..num_blocks {
        let block_offset = block_idx * block_align;
        let block = &wav.data[block_offset..block_offset + block_align];

        if channels == 1 {
            decode_ms_adpcm_block_mono(block, &standard_coeffs, &mut output)?;
        } else if channels == 2 {
            decode_ms_adpcm_block_stereo(block, &standard_coeffs, &mut output)?;
        } else {
            // >2 channels not standard for MS ADPCM
            return Err(AdpcmError::UnsupportedEncoding(None));
        }
    }

    Ok(output)
}

fn ms_adpcm_samples_per_block(channels: usize, block_align: usize) -> Result<usize, AdpcmError> {
    // Header overhead per block:
    // Mono: 7 bytes (predictor + delta + 2 samples)
    // Stereo: 14 bytes
    let overhead = 7 * channels;
    if block_align < overhead {
        return Err(AdpcmError::InvalidBlockAlign(block_align as u16));
    }
    let data_bytes = block_align - overhead;
    // Each byte contains 2 samples per channel
    let samples = 2 + data_bytes * 2 / channels;
    Ok(samples)
}

fn decode_ms_adpcm_block_mono(
    block: &[u8],
    coeffs: &[(i32, i32)],
    output: &mut Vec<f32>,
) -> Result<(), AdpcmError> {
    if block.len() < 7 {
        return Err(AdpcmError::UnexpectedEof);
    }

    let predictor = block[0] as usize;
    if predictor >= coeffs.len() {
        return Err(AdpcmError::InvalidCoefficients);
    }
    let (c1, c2) = coeffs[predictor];

    let mut delta = i16::from_le_bytes([block[1], block[2]]) as i32;
    let mut samp1 = i16::from_le_bytes([block[3], block[4]]) as i32;
    let mut samp2 = i16::from_le_bytes([block[5], block[6]]) as i32;

    output.push(samp2 as f32 / 32768.0);
    output.push(samp1 as f32 / 32768.0);

    // Nibbles start at byte 7
    for byte in &block[7..] {
        let high = (byte >> 4) as i32;
        let low = (byte & 0x0F) as i32;

        for nibble in [high, low] {
            // Predict
            let pred = ((samp1 * c1) + (samp2 * c2)) / 256;

            // Error term
            // Nibble is signed 4-bit (2's complement implementation often varies,
            // but MS ADPCM treats it as error offset scaled by delta)
            // Actually, MS ADPCM nibble is NOT treated as simple 4-bit signed.
            // It acts as an index/scale.
            // Wait, standard MS ADPCM:
            // nibble is signed 4-bit encoded correction.
            let signed_nibble = if nibble >= 8 { nibble - 16 } else { nibble };

            let new_samp = pred + (signed_nibble * delta);
            let clamped = new_samp.clamp(-32768, 32767);

            // Update delta
            const ADAPTATION_TABLE: [i32; 16] = [
                230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230,
            ];
            delta = (delta * ADAPTATION_TABLE[nibble as usize]) / 256;
            delta = delta.max(16);

            // Shuffle
            samp2 = samp1;
            samp1 = clamped;

            output.push(samp1 as f32 / 32768.0);
        }
    }
    Ok(())
}

fn decode_ms_adpcm_block_stereo(
    block: &[u8],
    coeffs: &[(i32, i32)],
    output: &mut Vec<f32>,
) -> Result<(), AdpcmError> {
    if block.len() < 14 {
        return Err(AdpcmError::UnexpectedEof);
    }

    let pred_l = block[0] as usize;
    let pred_r = block[1] as usize;
    if pred_l >= coeffs.len() || pred_r >= coeffs.len() {
        return Err(AdpcmError::InvalidCoefficients);
    }
    let (c1_l, c2_l) = coeffs[pred_l];
    let (c1_r, c2_r) = coeffs[pred_r];

    let mut delta_l = i16::from_le_bytes([block[2], block[3]]) as i32;
    let mut delta_r = i16::from_le_bytes([block[4], block[5]]) as i32;

    let mut samp1_l = i16::from_le_bytes([block[6], block[7]]) as i32;
    let mut samp1_r = i16::from_le_bytes([block[8], block[9]]) as i32;
    let mut samp2_l = i16::from_le_bytes([block[10], block[11]]) as i32;
    let mut samp2_r = i16::from_le_bytes([block[12], block[13]]) as i32;

    output.push(samp2_l as f32 / 32768.0);
    output.push(samp2_r as f32 / 32768.0);
    output.push(samp1_l as f32 / 32768.0);
    output.push(samp1_r as f32 / 32768.0);

    const ADAPTATION_TABLE: [i32; 16] = [
        230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230,
    ];

    for byte in &block[14..] {
        let nibble_l = (byte >> 4) as i32; // Left channel is high nibble
        let nibble_r = (byte & 0x0F) as i32; // Right channel is low nibble

        // --- Left ---
        let pred = ((samp1_l * c1_l) + (samp2_l * c2_l)) / 256;
        let signed_nibble = if nibble_l >= 8 {
            nibble_l - 16
        } else {
            nibble_l
        };
        let new_samp = pred + (signed_nibble * delta_l);
        let clamped_l = new_samp.clamp(-32768, 32767);
        delta_l = (delta_l * ADAPTATION_TABLE[nibble_l as usize]) / 256;
        delta_l = delta_l.max(16);
        samp2_l = samp1_l;
        samp1_l = clamped_l;

        // --- Right ---
        let pred = ((samp1_r * c1_r) + (samp2_r * c2_r)) / 256;
        let signed_nibble = if nibble_r >= 8 {
            nibble_r - 16
        } else {
            nibble_r
        };
        let new_samp = pred + (signed_nibble * delta_r);
        let clamped_r = new_samp.clamp(-32768, 32767);
        delta_r = (delta_r * ADAPTATION_TABLE[nibble_r as usize]) / 256;
        delta_r = delta_r.max(16);
        samp2_r = samp1_r;
        samp1_r = clamped_r;

        output.push(clamped_l as f32 / 32768.0);
        output.push(clamped_r as f32 / 32768.0);
    }
    Ok(())
}

// ============================================================================
// IMA ADPCM Implementation
// ============================================================================

const IMA_INDEX_TABLE: [i8; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

const IMA_STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15290, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

fn decode_ima_adpcm(wav: &Wav) -> Result<Vec<f32>, AdpcmError> {
    let channels = wav.channels as usize;
    let block_align = wav.block_align as usize;

    if block_align == 0 {
        return Err(AdpcmError::InvalidBlockAlign(0));
    }

    // Number of samples per block per channel
    // Header is 4 bytes per channel
    // ((BlockAlign - 4*Channels) / Channels) * 2 + 1
    // Wait, the +1 is the sample in the header.
    let samples_per_block = {
        let data_bytes = block_align - (4 * channels);
        // data_bytes is total bytes for all channels
        // data_bytes / channels = bytes per channel
        // bytes per channel * 2 = samples per channel (2 samples per byte)
        // + 1 sample from header
        (data_bytes * 2 / channels) + 1
    };

    let num_blocks = wav.data.len() / block_align;
    let mut output = Vec::with_capacity(num_blocks * samples_per_block * channels);

    for block_idx in 0..num_blocks {
        let block_offset = block_idx * block_align;
        let block = &wav.data[block_offset..block_offset + block_align];

        if channels == 1 {
            decode_ima_adpcm_block_mono(block, &mut output)?;
        } else if channels == 2 {
            // Stereo IMA ADPCM in WAV typically interleaves 32-bit words (4 bytes)
            // for L and R channels, but keep in mind the header is separate.
            // Actually, the header is usually:
            // [L Header (4)] [R Header (4)] [L Data (4)] [R Data (4)] [L Data (4)] ...
            decode_ima_adpcm_block_stereo(block, &mut output)?;
        } else {
            return Err(AdpcmError::UnsupportedEncoding(None));
        }
    }

    Ok(output)
}

fn decode_ima_adpcm_block_mono(block: &[u8], output: &mut Vec<f32>) -> Result<(), AdpcmError> {
    if block.len() < 4 {
        return Err(AdpcmError::UnexpectedEof);
    }

    let mut predictor = i16::from_le_bytes([block[0], block[1]]) as i32;
    let mut step_index = block[2] as i32;

    // Clamp initial state
    step_index = step_index.clamp(0, 88);

    // Emit header sample
    output.push(predictor as f32 / 32768.0);

    for byte in &block[4..] {
        let low = (byte & 0x0F) as i32;
        let high = (byte >> 4) as i32;

        for nibble in [low, high] {
            let step = IMA_STEP_TABLE[step_index as usize];
            let mut diff = step >> 3;
            if (nibble & 4) != 0 {
                diff += step;
            }
            if (nibble & 2) != 0 {
                diff += step >> 1;
            }
            if (nibble & 1) != 0 {
                diff += step >> 2;
            }

            if (nibble & 8) != 0 {
                predictor -= diff;
            } else {
                predictor += diff;
            }
            predictor = predictor.clamp(-32768, 32767);

            step_index += IMA_INDEX_TABLE[nibble as usize] as i32;
            step_index = step_index.clamp(0, 88);

            output.push(predictor as f32 / 32768.0);
        }
    }
    Ok(())
}

fn decode_ima_adpcm_block_stereo(block: &[u8], output: &mut Vec<f32>) -> Result<(), AdpcmError> {
    if block.len() < 8 {
        return Err(AdpcmError::UnexpectedEof);
    }

    let mut left_pred = i16::from_le_bytes([block[0], block[1]]) as i32;
    let mut left_step_idx = block[2] as i32;
    left_step_idx = left_step_idx.clamp(0, 88);

    let mut right_pred = i16::from_le_bytes([block[4], block[5]]) as i32;
    let mut right_step_idx = block[6] as i32;
    right_step_idx = right_step_idx.clamp(0, 88);

    output.push(left_pred as f32 / 32768.0);
    output.push(right_pred as f32 / 32768.0);

    // Data starts at 8
    // Layout is interleaved 4-byte (32-bit) words per channel
    // LLLL RRRR LLLL RRRR ...
    // We process chunks of 8 bytes (4L + 4R).

    let mut cursor = 8;
    while cursor + 8 <= block.len() {
        let left_chunk = &block[cursor..cursor + 4];
        let right_chunk = &block[cursor + 4..cursor + 8];
        cursor += 8;

        // We process 8 samples (4 bytes * 2 samples/byte) for Left
        // and 8 samples for Right.
        // But we must output them interleaved: L R L R...

        let mut l_samples = [0f32; 8];
        let mut r_samples = [0f32; 8];

        // Decode Left Chunk
        for (i, &byte) in left_chunk.iter().enumerate() {
            let low = (byte & 0x0F) as i32;
            let high = (byte >> 4) as i32;
            for (nib_idx, nibble) in [low, high].into_iter().enumerate() {
                let step = IMA_STEP_TABLE[left_step_idx as usize];
                let mut diff = step >> 3;
                if (nibble & 4) != 0 {
                    diff += step;
                }
                if (nibble & 2) != 0 {
                    diff += step >> 1;
                }
                if (nibble & 1) != 0 {
                    diff += step >> 2;
                }
                if (nibble & 8) != 0 {
                    left_pred -= diff;
                } else {
                    left_pred += diff;
                }
                left_pred = left_pred.clamp(-32768, 32767);
                left_step_idx += IMA_INDEX_TABLE[nibble as usize] as i32;
                left_step_idx = left_step_idx.clamp(0, 88);
                l_samples[i * 2 + nib_idx] = left_pred as f32 / 32768.0;
            }
        }

        // Decode Right Chunk
        for (i, &byte) in right_chunk.iter().enumerate() {
            let low = (byte & 0x0F) as i32;
            let high = (byte >> 4) as i32;
            for (nib_idx, nibble) in [low, high].into_iter().enumerate() {
                let step = IMA_STEP_TABLE[right_step_idx as usize];
                let mut diff = step >> 3;
                if (nibble & 4) != 0 {
                    diff += step;
                }
                if (nibble & 2) != 0 {
                    diff += step >> 1;
                }
                if (nibble & 1) != 0 {
                    diff += step >> 2;
                }
                if (nibble & 8) != 0 {
                    right_pred -= diff;
                } else {
                    right_pred += diff;
                }
                right_pred = right_pred.clamp(-32768, 32767);
                right_step_idx += IMA_INDEX_TABLE[nibble as usize] as i32;
                right_step_idx = right_step_idx.clamp(0, 88);
                r_samples[i * 2 + nib_idx] = right_pred as f32 / 32768.0;
            }
        }

        for i in 0..8 {
            output.push(l_samples[i]);
            output.push(r_samples[i]);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::{WavEncodingCode, WavType, WavWaveMetadata};

    // Helper to create a Wav struct
    fn make_wav(encoding: WavEncoding, channels: u16, block_align: u16, data: Vec<u8>) -> Wav {
        Wav::new_wave(
            WavType::Vo,
            WavWaveMetadata {
                encoding: WavEncodingCode::from(encoding),
                channels,
                sample_rate: 44100,
                bytes_per_sec: 0, // Ignored
                block_align,
                bits_per_sample: 4, // ADPCM is usually 4-bit
            },
            data,
        )
    }

    #[test]
    fn test_ms_adpcm_mono_header() {
        // Minimal MS ADPCM block: 7 bytes
        // Predictor 0, Delta 16, Samp1 0, Samp2 0
        let data = vec![
            0x00, // Predictor 0
            0x10, 0x00, // Delta 16
            0x00, 0x00, // Samp1 0
            0x00, 0x00, // Samp2 0
                  // No extra nibbles
        ];
        let wav = make_wav(WavEncoding::MsAdpcm, 1, 7, data);
        let samples = decode_adpcm_as_float(&wav).unwrap();
        // Should produce 2 samples (the header samples)
        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0], 0.0);
        assert_eq!(samples[1], 0.0);
    }

    #[test]
    fn test_ima_adpcm_mono_header() {
        // Minimal IMA ADPCM block: 4 bytes
        // Pred 0, StepIdx 0
        let data = vec![
            0x00, 0x00, // Pred 0
            0x00, 0x00, // StepIdx 0, Reserved 0
                  // No extra nibbles
        ];
        let wav = make_wav(WavEncoding::ImaAdpcm, 1, 4, data);
        let samples = decode_adpcm_as_float(&wav).unwrap();
        // Should produce 1 sample (the header sample)
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0], 0.0);
    }

    #[test]
    fn test_unsupported_encoding() {
        let wav = make_wav(WavEncoding::Pcm, 1, 2, vec![]);
        let err = decode_adpcm_as_float(&wav).unwrap_err();
        assert!(matches!(err, AdpcmError::UnsupportedEncoding(_)));
    }
}
