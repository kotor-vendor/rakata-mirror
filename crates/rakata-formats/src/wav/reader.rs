//! WAV binary reader.

use std::io::Read;

use super::{
    binary, Wav, WavEncodingCode, WavError, WavType, WavWaveMetadata, WavWrapperKind,
    DATA_CHUNK_ID, FMT_CHUNK_ID, MP3_IN_WAV_HEADER_SIZE, MP3_IN_WAV_RIFF_SIZE, RIFF_MAGIC,
    SFX_HEADER_SIZE, SFX_MAGIC, VO_HEADER_SIZE, WAVE_MAGIC,
};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::{DecodeBinary, EncodeBinary};
    use crate::wav::{
        write_wav_to_vec, write_wav_to_vec_with_options, WavAudioFormat, WavEncoding, WavWriteMode,
        WavWriteOptions,
    };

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
