//! VIS ASCII writer.

use std::io::{Cursor, Write};

use crate::binary;

use super::{Vis, VisError};

/// Writes a VIS graph to a writer.
///
/// # Errors
///
/// [`VisError::InvalidRoom`] when a room name is empty or holds whitespace,
/// which the line-per-room grammar has no way to represent,
/// [`VisError::TextEncoding`] when a name has no Windows-1252 form, and
/// [`VisError::Io`] when the writer fails.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, vis))
)]
pub fn write_vis<W: Write>(writer: &mut W, vis: &Vis) -> Result<(), VisError> {
    for (observer, observed) in vis.visibility() {
        validate_room_token(observer)?;
        binary::write_cp1252(
            writer,
            &format!("{observer} {}\n", observed.len()),
            format!("observer `{observer}`"),
            |context, source| VisError::TextEncoding { context, source },
        )?;
        for room in observed {
            validate_room_token(room)?;
            binary::write_cp1252(
                writer,
                &format!("  {room}\n"),
                format!("edge `{observer}` -> `{room}`"),
                |context, source| VisError::TextEncoding { context, source },
            )?;
        }
    }
    Ok(())
}

/// Serializes a VIS graph to bytes.
///
/// # Errors
///
/// [`VisError::InvalidRoom`] and [`VisError::TextEncoding`] on the terms
/// [`write_vis`] gives. The `Vec` target has no I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(vis)))]
pub fn write_vis_to_vec(vis: &Vis) -> Result<Vec<u8>, VisError> {
    let mut cursor = Cursor::new(Vec::new());
    write_vis(&mut cursor, vis)?;
    Ok(cursor.into_inner())
}

fn validate_room_token(room: &str) -> Result<(), VisError> {
    if room.is_empty() || room.chars().any(char::is_whitespace) {
        return Err(VisError::InvalidRoom(room.to_string()));
    }
    Ok(())
}
