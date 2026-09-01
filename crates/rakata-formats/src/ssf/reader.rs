//! SSF binary reader.

use std::io::Read;

use rakata_core::StrRef;

use crate::binary;

use super::{
    Ssf, SsfBinaryError, FILE_HEADER_SIZE, SOUND_ENTRY_SIZE, SOUND_SLOT_COUNT, SSF_MAGIC,
    SSF_VERSION_V11,
};

/// Reads an SSF file from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// [`SsfBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_ssf_from_bytes`] reports for the bytes it collected.
pub fn read_ssf<R: Read>(reader: &mut R) -> Result<Ssf, SsfBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_ssf_from_bytes(&bytes)
}

/// Reads an SSF file directly from bytes.
///
/// # Errors
///
/// [`SsfBinaryError::InvalidMagic`] and [`SsfBinaryError::InvalidVersion`] for
/// a header that is not an SSF v1.1, [`SsfBinaryError::InvalidHeader`] when
/// the sound-table offset overlaps the header or its entries run past the end
/// of `bytes`, and [`SsfBinaryError::InvalidData`] when the bytes trailing the
/// core table are not a whole number of entries. Those trailing entries are
/// kept, which is what lets a file carrying more than the documented slots
/// round-trip.
pub fn read_ssf_from_bytes(bytes: &[u8]) -> Result<Ssf, SsfBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(SsfBinaryError::InvalidHeader(
            "file smaller than SSF header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    if magic != SSF_MAGIC {
        return Err(SsfBinaryError::InvalidMagic(magic));
    }

    let version = binary::read_fourcc(bytes, 4)?;
    if version != SSF_VERSION_V11 {
        return Err(SsfBinaryError::InvalidVersion(version));
    }

    let sound_table_offset = binary::read_u32(bytes, 8)?;
    let sound_table_offset_usize =
        binary::checked_to_usize(sound_table_offset, "sound_table_offset")?;
    if sound_table_offset_usize < FILE_HEADER_SIZE {
        return Err(SsfBinaryError::InvalidHeader(
            "sound table offset overlaps SSF header".into(),
        ));
    }

    let core_table_size = SOUND_SLOT_COUNT
        .checked_mul(SOUND_ENTRY_SIZE)
        .ok_or_else(|| SsfBinaryError::InvalidHeader("core table size overflow".into()))?;
    binary::check_slice_in_bounds(
        bytes,
        sound_table_offset_usize,
        core_table_size,
        "sound table",
    )?;

    // Read core sound table: each entry is a 4-byte StrRef stored as i32 LE.
    // Reinterpret u32 -> i32 via LE byte pattern to preserve sign (-1 = unset).
    let mut sounds = [StrRef::invalid(); SOUND_SLOT_COUNT];
    for (index, slot) in sounds.iter_mut().enumerate() {
        let base = sound_table_offset_usize + index * SOUND_ENTRY_SIZE;
        let raw = binary::read_u32(bytes, base)?;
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
        let raw = binary::read_u32(bytes, base)?;
        reserved_entries.push(StrRef::from_raw(i32::from_le_bytes(raw.to_le_bytes())));
    }

    Ok(Ssf {
        sound_table_offset,
        sounds,
        reserved_entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssf::{
        write_ssf_to_vec, SsfSoundSlot, CANONICAL_RESERVED_ENTRY_COUNT, SOUND_SLOT_COUNT,
    };

    const TEST_SSF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.ssf"
    ));
    const ITHORIAN_SSF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/n_ithorian.ssf"
    ));
    const CORRUPTED_SSF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test_corrupted.ssf"
    ));

    #[test]
    fn parses_ssf_fixture() {
        let ssf = read_ssf_from_bytes(TEST_SSF).expect("fixture should parse");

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
    fn parses_ithorian_ssf_fixture() {
        let ssf = read_ssf_from_bytes(ITHORIAN_SSF).expect("fixture should parse");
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
        let parsed = read_ssf_from_bytes(TEST_SSF).expect("fixture should parse");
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
        let err = read_ssf_from_bytes(CORRUPTED_SSF).expect_err("must fail");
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
