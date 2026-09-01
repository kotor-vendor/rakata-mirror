//! TPC binary writer.

use std::io::{Cursor, Write};

use super::{expected_payload_size, write_header, Tpc, TpcBinaryError};

/// Writes TPC data to a writer.
///
/// # Errors
///
/// [`TpcBinaryError::ValueOverflow`] when a dimension or payload size exceeds
/// its on-disk width, [`TpcBinaryError::UnsupportedPixelType`] for an encoding
/// with no on-disk form, and [`TpcBinaryError::Io`] when the writer fails. A
/// partial file may already have been written in the last case.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(
        level = "debug",
        skip(writer, tpc),
        fields(pixel_type = tpc.header.pixel_type, mipmap_count = tpc.header.mipmap_count)
    )
)]
pub fn write_tpc<W: Write>(writer: &mut W, tpc: &Tpc) -> Result<(), TpcBinaryError> {
    let expected_payload_size = expected_payload_size(&tpc.header)?;
    if expected_payload_size != tpc.payload.len() {
        return Err(TpcBinaryError::InvalidData(format!(
            "payload length mismatch: expected {expected_payload_size}, got {}",
            tpc.payload.len()
        )));
    }

    write_header(writer, &tpc.header)?;
    writer.write_all(&tpc.payload)?;
    writer.write_all(&tpc.txi_footer)?;
    crate::trace_debug!(
        payload_len = tpc.payload.len(),
        txi_footer_len = tpc.txi_footer.len(),
        "wrote tpc to writer"
    );
    Ok(())
}

/// Serializes TPC data to a byte vector.
///
/// # Errors
///
/// [`TpcBinaryError::ValueOverflow`] and
/// [`TpcBinaryError::UnsupportedPixelType`] on the terms [`write_tpc`] gives.
/// The `Vec` target has no I/O to fail at.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(
        level = "debug",
        skip(tpc),
        fields(pixel_type = tpc.header.pixel_type, mipmap_count = tpc.header.mipmap_count)
    )
)]
pub fn write_tpc_to_vec(tpc: &Tpc) -> Result<Vec<u8>, TpcBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_tpc(&mut cursor, tpc)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized tpc to vec");
    Ok(bytes)
}
