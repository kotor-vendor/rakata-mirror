//! SSF binary writer.

use std::io::{Cursor, Write};

use crate::binary::{checked_to_usize, write_u32};

use super::{Ssf, SsfBinaryError, FILE_HEADER_SIZE, SSF_MAGIC, SSF_VERSION_V11};

/// Writes an SSF file to a writer.
pub fn write_ssf<W: Write>(writer: &mut W, ssf: &Ssf) -> Result<(), SsfBinaryError> {
    let sound_table_offset = checked_to_usize(ssf.sound_table_offset, "sound_table_offset")?;
    if sound_table_offset < FILE_HEADER_SIZE {
        return Err(SsfBinaryError::InvalidHeader(
            "sound table offset overlaps SSF header".into(),
        ));
    }

    writer.write_all(&SSF_MAGIC)?;
    writer.write_all(&SSF_VERSION_V11)?;
    write_u32(writer, ssf.sound_table_offset)?;

    if sound_table_offset > FILE_HEADER_SIZE {
        writer.write_all(&vec![0_u8; sound_table_offset - FILE_HEADER_SIZE])?;
    }

    for strref in &ssf.sounds {
        writer.write_all(&strref.raw().to_le_bytes())?;
    }

    for strref in &ssf.reserved_entries {
        writer.write_all(&strref.raw().to_le_bytes())?;
    }

    Ok(())
}

/// Serializes an SSF file into bytes.
pub fn write_ssf_to_vec(ssf: &Ssf) -> Result<Vec<u8>, SsfBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_ssf(&mut cursor, ssf)?;
    Ok(cursor.into_inner())
}
