//! DDS binary writer.

use std::io::{Cursor, Write};

use crate::binary::{write_f32, write_u32, write_u8};

use super::{
    validate_canonical_standard_d3d_format, CResDdsHeader, Dds, DdsBinaryError, DdsSourceFlavor,
};

/// Writes DDS data to a writer.
///
/// Dispatches on `source_flavor`: if the container was decoded from a
/// `CResDDS` prefix header, the output is re-emitted in that format
/// (20-byte prefix + raw payload).  Otherwise the standard `DDS `
/// container is written.
///
/// # Errors
///
/// [`DdsBinaryError::InvalidHeader`] when a standard container carries DXT3,
/// which vanilla never writes and this crate refuses to emit; the check runs
/// before anything is written. [`DdsBinaryError::Io`] and
/// [`DdsBinaryError::Ddsfile`] come from the write itself and can leave a
/// partial file. The prefixed `CResDDS` flavour skips the format check, since
/// its payload is copied rather than re-encoded.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, dds))
)]
pub fn write_dds<W: Write>(writer: &mut W, dds: &Dds) -> Result<(), DdsBinaryError> {
    match &dds.source_flavor {
        DdsSourceFlavor::CResDds(cresdds) => write_cresdds_prefix(writer, dds, cresdds),
        DdsSourceFlavor::Standard => {
            if let Some(format) = dds.d3d_format() {
                validate_canonical_standard_d3d_format(format)?;
            }
            dds.to_ddsfile().write(writer).map_err(DdsBinaryError::from)
        }
    }
}

/// Writes the 20-byte CResDDS prefix header followed by the raw surface payload.
///
/// Format (`0x14` bytes):
/// - `+0x00` `u32 LE`: width
/// - `+0x04` `u32 LE`: height
/// - `+0x08` `u8`: bytes-per-pixel code (`3`=DXT1, `4`=DXT5)
/// - `+0x09..+0x0B` `[u8; 3]`: reserved gap bytes (preserved verbatim)
/// - `+0x0C` `u32 LE`: base-level payload size
/// - `+0x10` `f32 LE`: alpha-mean metadata
///
/// Ghidra evidence: `CResDDS::OnResourceServiced` (`0x00710f30`),
/// `CResDDS::GetDDSAttrib` (`0x00710ee0`).
fn write_cresdds_prefix<W: Write>(
    writer: &mut W,
    dds: &Dds,
    cresdds: &CResDdsHeader,
) -> Result<(), DdsBinaryError> {
    write_u32(writer, cresdds.width)?;
    write_u32(writer, cresdds.height)?;
    write_u8(writer, cresdds.bytes_per_pixel_code)?;
    writer.write_all(&cresdds.reserved_gap_bytes)?;
    write_u32(writer, cresdds.base_level_data_size)?;
    write_f32(writer, cresdds.alpha_mean)?;
    writer.write_all(&dds.data)?;
    Ok(())
}

/// Serializes DDS data to a byte vector.
///
/// # Errors
///
/// [`DdsBinaryError::InvalidHeader`] on the terms [`write_dds`] gives, and
/// [`DdsBinaryError::Ddsfile`] from encoding a standard container. The `Vec`
/// target has no I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(dds)))]
pub fn write_dds_to_vec(dds: &Dds) -> Result<Vec<u8>, DdsBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_dds(&mut cursor, dds)?;
    Ok(cursor.into_inner())
}
