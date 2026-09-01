//! LTR binary writer.

use std::io::{Cursor, Write};

use crate::binary::{write_f32, write_u8};

use super::{
    Ltr, LtrBinaryError, LtrProbabilityBlock, LTR_CHARACTER_COUNT_U8, LTR_MAGIC, LTR_VERSION_V10,
};

/// Writes an LTR file to a writer.
///
/// # Errors
///
/// [`LtrBinaryError::UnsupportedLetterCount`] when the alphabet size has no
/// on-disk table shape, and [`LtrBinaryError::Io`] when the writer fails. A
/// partial file may already have been written in the second case.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, ltr))
)]
pub fn write_ltr<W: Write>(writer: &mut W, ltr: &Ltr) -> Result<(), LtrBinaryError> {
    writer.write_all(&LTR_MAGIC)?;
    writer.write_all(&LTR_VERSION_V10)?;
    write_u8(writer, LTR_CHARACTER_COUNT_U8)?;

    write_block(writer, &ltr.singles)?;
    for block in ltr.doubles.iter() {
        write_block(writer, block)?;
    }
    for row in ltr.triples.iter() {
        for block in row.iter() {
            write_block(writer, block)?;
        }
    }

    Ok(())
}

/// Serializes an LTR file into a byte vector.
///
/// # Errors
///
/// [`LtrBinaryError::UnsupportedLetterCount`] when the alphabet size has no
/// on-disk table shape. The `Vec` target has no I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(ltr)))]
pub fn write_ltr_to_vec(ltr: &Ltr) -> Result<Vec<u8>, LtrBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_ltr(&mut cursor, ltr)?;
    Ok(cursor.into_inner())
}

fn write_block<W: Write>(
    writer: &mut W,
    block: &LtrProbabilityBlock,
) -> Result<(), LtrBinaryError> {
    for chance in block
        .start
        .iter()
        .chain(block.middle.iter())
        .chain(block.end.iter())
    {
        write_f32(writer, *chance)?;
    }
    Ok(())
}
