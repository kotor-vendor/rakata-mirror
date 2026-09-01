//! LIP binary reader.

use std::io::Read;

use crate::binary;

use super::{
    Lip, LipBinaryError, LipKeyframe, LipShapeCode, FILE_HEADER_SIZE, KEYFRAME_ENTRY_SIZE,
    LIP_MAGIC, LIP_VERSION_V10,
};

/// Reads a LIP file from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// [`LipBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_lip_from_bytes`] reports for the bytes it collected.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_lip<R: Read>(reader: &mut R) -> Result<Lip, LipBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_lip_from_bytes(&bytes)
}

/// Reads a LIP file directly from bytes.
///
/// # Errors
///
/// [`LipBinaryError::InvalidHeader`] when `bytes` are shorter than the header
/// or its keyframe count runs past the end, [`LipBinaryError::InvalidMagic`]
/// when the signature is not `LIP `, [`LipBinaryError::InvalidVersion`] for a
/// version other than v1.0, and [`LipBinaryError::InvalidData`] when a
/// keyframe's shape byte falls off the end. A shape code the engine does not
/// define is kept rather than rejected, so an unknown one round-trips.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_lip_from_bytes(bytes: &[u8]) -> Result<Lip, LipBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(LipBinaryError::InvalidHeader(
            "file smaller than LIP header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    if magic != LIP_MAGIC {
        return Err(LipBinaryError::InvalidMagic(magic));
    }

    let version = binary::read_fourcc(bytes, 4)?;
    if version != LIP_VERSION_V10 {
        return Err(LipBinaryError::InvalidVersion(version));
    }

    let length = binary::read_f32(bytes, 8)?;
    let entry_count = binary::checked_to_usize(binary::read_u32(bytes, 12)?, "entry_count")?;
    let keyframes_table_size = entry_count
        .checked_mul(KEYFRAME_ENTRY_SIZE)
        .ok_or_else(|| LipBinaryError::InvalidHeader("keyframe table size overflow".into()))?;
    binary::check_slice_in_bounds(
        bytes,
        FILE_HEADER_SIZE,
        keyframes_table_size,
        "keyframe table",
    )?;

    let mut keyframes = Vec::with_capacity(entry_count);
    for entry_index in 0..entry_count {
        let base = FILE_HEADER_SIZE + entry_index * KEYFRAME_ENTRY_SIZE;
        let time = binary::read_f32(bytes, base)?;
        let shape = *bytes
            .get(base + 4)
            .ok_or_else(|| LipBinaryError::InvalidData("shape byte missing".into()))?;

        keyframes.push(LipKeyframe {
            time,
            shape: LipShapeCode::from_raw_id(shape),
        });
    }

    Ok(Lip { length, keyframes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lip::{write_lip_to_vec, LipShape};

    const TEST_LIP: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.lip"
    ));
    const CORRUPTED_LIP: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test_corrupted.lip"
    ));

    #[test]
    fn parses_lip_fixture() {
        let lip = read_lip_from_bytes(TEST_LIP).expect("fixture should parse");
        assert!((lip.length - 1.5).abs() < f32::EPSILON);
        assert_eq!(lip.keyframes.len(), 3);

        assert_eq!(lip.keyframes[0].shape.raw_id(), 0);
        assert_eq!(lip.keyframes[1].shape.raw_id(), 5);
        assert_eq!(lip.keyframes[2].shape.raw_id(), 10);

        assert!((lip.keyframes[0].time - 0.0).abs() < 0.0001);
        assert!((lip.keyframes[1].time - 0.7777).abs() < 0.0001);
        assert!((lip.keyframes[2].time - 1.25).abs() < 0.0001);
    }

    #[test]
    fn roundtrip_synthetic_lip() {
        let mut lip = Lip::new();
        lip.length = 2.75;
        lip.push_keyframe_with_shape(0.0, LipShapeCode::from(LipShape::Neutral));
        lip.push_keyframe_with_shape(1.0, LipShapeCode::from(LipShape::Th));
        lip.push_keyframe(2.5, 200);

        let bytes = write_lip_to_vec(&lip).expect("write should succeed");
        let parsed = read_lip_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, lip);
        assert!(!parsed.keyframes[2].shape.is_known());
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_lip() {
        let mut lip = Lip::new();
        lip.length = 1.25;
        lip.push_keyframe(0.0, 0);
        lip.push_keyframe(0.5, 7);
        lip.push_keyframe(1.0, 15);

        let first = write_lip_to_vec(&lip).expect("first write should succeed");
        let second = write_lip_to_vec(&lip).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_lip_from_bytes(TEST_LIP).expect("fixture should parse");
        let bytes = write_lip_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_lip_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&LIP_VERSION_V10);

        let err = read_lip_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LipBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&LIP_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");

        let err = read_lip_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LipBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_lip_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LipBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_truncated_or_corrupted_fixture() {
        let err = read_lip_from_bytes(CORRUPTED_LIP).expect_err("must fail");
        assert!(matches!(
            err,
            LipBinaryError::InvalidHeader(_) | LipBinaryError::InvalidData(_)
        ));
    }

    #[test]
    fn shape_wrapper_maps_known_and_unknown_values() {
        assert_eq!(
            LipShapeCode::from_raw_id(0).known_shape(),
            Some(LipShape::Neutral)
        );
        assert_eq!(
            LipShapeCode::from_raw_id(15).known_shape(),
            Some(LipShape::Kg)
        );
        assert_eq!(LipShapeCode::from_raw_id(16).known_shape(), None);
    }
}
