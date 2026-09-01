//! LTR binary reader.

use std::io::Read;

use crate::binary;

use super::{
    Ltr, LtrBinaryError, LtrProbabilityBlock, EXPECTED_FILE_SIZE, FILE_HEADER_SIZE,
    FLOAT_SIZE_BYTES, LTR_CHARACTER_COUNT, LTR_MAGIC, LTR_VERSION_V10,
};

/// Reads an LTR file from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// [`LtrBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_ltr_from_bytes`] reports for the bytes it collected.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_ltr<R: Read>(reader: &mut R) -> Result<Ltr, LtrBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_ltr_from_bytes(&bytes)
}

/// Reads an LTR file directly from bytes.
///
/// # Errors
///
/// [`LtrBinaryError::InvalidMagic`] and [`LtrBinaryError::InvalidVersion`] for
/// a header that is not an LTR of a supported version,
/// [`LtrBinaryError::UnsupportedLetterCount`] for an alphabet size this reader
/// has no table shape for, and [`LtrBinaryError::InvalidHeader`] when the
/// probability tables run past the end of `bytes`.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_ltr_from_bytes(bytes: &[u8]) -> Result<Ltr, LtrBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(LtrBinaryError::InvalidHeader(
            "file smaller than LTR header".into(),
        ));
    }

    let magic = read_fourcc(bytes, 0)?;
    if magic != LTR_MAGIC {
        return Err(LtrBinaryError::InvalidMagic(magic));
    }

    let version = read_fourcc(bytes, 4)?;
    if version != LTR_VERSION_V10 {
        return Err(LtrBinaryError::InvalidVersion(version));
    }

    let letter_count = bytes[8];
    if usize::from(letter_count) != LTR_CHARACTER_COUNT {
        return Err(LtrBinaryError::UnsupportedLetterCount(letter_count));
    }

    if bytes.len() < EXPECTED_FILE_SIZE {
        return Err(LtrBinaryError::InvalidHeader(format!(
            "file smaller than expected LTR payload: expected at least {EXPECTED_FILE_SIZE} bytes, got {}",
            bytes.len()
        )));
    }

    let mut offset = FILE_HEADER_SIZE;
    let mut ltr = Ltr::new();

    ltr.singles = read_block(bytes, &mut offset)?;
    for block in ltr.doubles.iter_mut() {
        *block = read_block(bytes, &mut offset)?;
    }
    for row in ltr.triples.iter_mut() {
        for block in row.iter_mut() {
            *block = read_block(bytes, &mut offset)?;
        }
    }

    Ok(ltr)
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], LtrBinaryError> {
    binary::read_fourcc(bytes, offset).map_err(|err| LtrBinaryError::InvalidHeader(err.to_string()))
}

fn read_next_f32(bytes: &[u8], offset: &mut usize) -> Result<f32, LtrBinaryError> {
    let value = binary::read_f32(bytes, *offset)
        .map_err(|err| LtrBinaryError::InvalidData(err.to_string()))?;
    *offset = offset
        .checked_add(FLOAT_SIZE_BYTES)
        .ok_or_else(|| LtrBinaryError::InvalidData("float offset overflow".into()))?;
    Ok(value)
}

fn read_block(bytes: &[u8], offset: &mut usize) -> Result<LtrProbabilityBlock, LtrBinaryError> {
    let mut block = LtrProbabilityBlock::new();

    for chance in &mut block.start {
        *chance = read_next_f32(bytes, offset)?;
    }
    for chance in &mut block.middle {
        *chance = read_next_f32(bytes, offset)?;
    }
    for chance in &mut block.end {
        *chance = read_next_f32(bytes, offset)?;
    }

    Ok(block)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::ltr::{write_ltr, write_ltr_to_vec};

    // TODO(ltr-fixture-parity): Add fixture-driven LTR parity tests
    fn sample_ltr() -> Ltr {
        let mut ltr = Ltr::new();
        ltr.singles.start[0] = 0.95;
        ltr.singles.middle[1] = 0.80;
        ltr.singles.end[2] = 0.40;
        ltr.doubles[3].start[4] = 0.65;
        ltr.doubles[5].middle[6] = 0.50;
        ltr.doubles[7].end[8] = 0.35;
        ltr.triples[9][10].start[11] = 0.70;
        ltr.triples[12][13].middle[14] = 0.55;
        ltr.triples[15][16].end[17] = 0.45;
        ltr
    }

    #[test]
    fn roundtrip_synthetic_ltr() {
        let ltr = sample_ltr();
        let bytes = write_ltr_to_vec(&ltr).expect("write should succeed");
        let parsed = read_ltr_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, ltr);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_ltr() {
        let ltr = sample_ltr();
        let first = write_ltr_to_vec(&ltr).expect("first write should succeed");
        let second = write_ltr_to_vec(&ltr).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn read_write_roundtrip_via_io_traits() {
        let ltr = sample_ltr();
        let mut out = Vec::new();
        write_ltr(&mut out, &ltr).expect("write should succeed");
        let parsed = read_ltr(&mut Cursor::new(out)).expect("read should succeed");
        assert_eq!(parsed, ltr);
    }

    #[test]
    fn writer_emits_expected_ltr_size() {
        let ltr = Ltr::new();
        let bytes = write_ltr_to_vec(&ltr).expect("write should succeed");
        assert_eq!(bytes.len(), EXPECTED_FILE_SIZE);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes[0] = b'X';
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes[4] = b'X';
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_unsupported_letter_count() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes[8] = 26;
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::UnsupportedLetterCount(26)));
    }

    #[test]
    fn rejects_truncated_payload() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes.truncate(bytes.len() - 1);
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidHeader(_)));
    }
}
