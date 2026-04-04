//! LIP binary writer.

use std::io::{Cursor, Write};

use crate::binary::{write_f32, write_u32, write_u8};

use super::{Lip, LipBinaryError, LIP_MAGIC, LIP_VERSION_V10};

/// Writes a LIP file to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, lip))
)]
pub fn write_lip<W: Write>(writer: &mut W, lip: &Lip) -> Result<(), LipBinaryError> {
    let entry_count = u32::try_from(lip.keyframes.len())
        .map_err(|_| LipBinaryError::ValueOverflow("entry_count"))?;

    writer.write_all(&LIP_MAGIC)?;
    writer.write_all(&LIP_VERSION_V10)?;
    write_f32(writer, lip.length)?;
    write_u32(writer, entry_count)?;

    for keyframe in &lip.keyframes {
        write_f32(writer, keyframe.time)?;
        write_u8(writer, keyframe.shape.raw_id())?;
    }

    Ok(())
}

/// Serializes a LIP file into bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(lip)))]
pub fn write_lip_to_vec(lip: &Lip) -> Result<Vec<u8>, LipBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_lip(&mut cursor, lip)?;
    Ok(cursor.into_inner())
}
