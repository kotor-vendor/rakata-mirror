//! TGA (Targa) writer.

use std::io::{Cursor, Write};

use crate::binary::{write_u16, write_u8};

use super::{validate_rgba_len, Tga, TgaBinaryError};

/// Writes TGA data to a writer.
///
/// Output is always canonical: uncompressed true-color 32-bit BGRA with
/// top-left origin and 8-bit alpha.
///
/// # Errors
///
/// [`TgaBinaryError::InvalidHeader`] when the image id is longer than the 255
/// bytes its length field holds, and [`TgaBinaryError::Io`] when the writer
/// fails, which can leave a partial file.
///
/// The input's own compression and colour-map settings are not errors. Output
/// is always the canonical form, so a run-length encoded image read in comes
/// back out uncompressed.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, tga))
)]
pub fn write_tga<W: Write>(writer: &mut W, tga: &Tga) -> Result<(), TgaBinaryError> {
    validate_rgba_len(tga.header.width, tga.header.height, &tga.rgba_pixels)?;
    write_tga_canonical(writer, tga)
}

/// Serializes TGA data into a byte vector.
///
/// # Errors
///
/// [`TgaBinaryError::InvalidHeader`] on the terms [`write_tga`] gives. The
/// `Vec` target has no I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(tga)))]
pub fn write_tga_to_vec(tga: &Tga) -> Result<Vec<u8>, TgaBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_tga(&mut cursor, tga)?;
    Ok(cursor.into_inner())
}

fn write_tga_canonical<W: Write>(writer: &mut W, tga: &Tga) -> Result<(), TgaBinaryError> {
    let id_len = u8::try_from(tga.image_id.len())
        .map_err(|_| TgaBinaryError::InvalidHeader("image_id is longer than 255 bytes".into()))?;

    write_u8(writer, id_len)?;
    write_u8(writer, 0)?; // no color map
    write_u8(writer, 2)?; // uncompressed true-color

    write_u16(writer, 0)?; // color_map_start
    write_u16(writer, 0)?; // color_map_len
    write_u8(writer, 0)?; // color_map_depth

    write_u16(writer, 0)?; // x_origin
    write_u16(writer, 0)?; // y_origin
    write_u16(writer, tga.header.width)?;
    write_u16(writer, tga.header.height)?;
    write_u8(writer, 32)?; // pixel depth
    write_u8(writer, 0x20 | 0x08)?; // top-left origin + 8-bit alpha
    writer.write_all(&tga.image_id)?;
    write_truecolor_uncompressed(writer, &tga.rgba_pixels, true)?;
    Ok(())
}

fn write_truecolor_uncompressed<W: Write>(
    writer: &mut W,
    rgba_pixels: &[u8],
    include_alpha: bool,
) -> Result<(), TgaBinaryError> {
    for rgba in rgba_pixels.chunks_exact(4) {
        if include_alpha {
            writer.write_all(&[rgba[2], rgba[1], rgba[0], rgba[3]])?;
        } else {
            writer.write_all(&[rgba[2], rgba[1], rgba[0]])?;
        }
    }
    Ok(())
}
