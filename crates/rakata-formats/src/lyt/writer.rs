//! LYT ASCII writer.

use std::io::{Cursor, Write};

use crate::binary;

use super::{Lyt, LytError};

const LYT_LINE_SEP: &str = "\r\n";
const LYT_INDENT: &str = "   ";

/// Writes a LYT layout to a writer.
///
/// # Errors
///
/// [`LytError::InvalidName`] when a room or track name holds whitespace,
/// which the whitespace-separated grammar cannot represent,
/// [`LytError::TextEncoding`] when a name has no Windows-1252 form, and
/// [`LytError::Io`] when the writer fails.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, lyt))
)]
pub fn write_lyt<W: Write>(writer: &mut W, lyt: &Lyt) -> Result<(), LytError> {
    write_cp1252(
        writer,
        &format!("beginlayout{LYT_LINE_SEP}"),
        "header".into(),
    )?;

    write_cp1252(
        writer,
        &format!("{LYT_INDENT}roomcount {}{LYT_LINE_SEP}", lyt.rooms.len()),
        "roomcount".into(),
    )?;
    for room in &lyt.rooms {
        validate_name_token("room.model", &room.model)?;
        write_cp1252(
            writer,
            &format!(
                "{LYT_INDENT}{LYT_INDENT}{} {} {} {}{LYT_LINE_SEP}",
                room.model,
                fmt_f32(room.position.x),
                fmt_f32(room.position.y),
                fmt_f32(room.position.z)
            ),
            format!("room `{}`", room.model),
        )?;
    }

    write_cp1252(
        writer,
        &format!("{LYT_INDENT}trackcount {}{LYT_LINE_SEP}", lyt.tracks.len()),
        "trackcount".into(),
    )?;
    for track in &lyt.tracks {
        validate_name_token("track.model", &track.model)?;
        write_cp1252(
            writer,
            &format!(
                "{LYT_INDENT}{LYT_INDENT}{} {} {} {}{LYT_LINE_SEP}",
                track.model,
                fmt_f32(track.position.x),
                fmt_f32(track.position.y),
                fmt_f32(track.position.z)
            ),
            format!("track `{}`", track.model),
        )?;
    }

    write_cp1252(
        writer,
        &format!(
            "{LYT_INDENT}obstaclecount {}{LYT_LINE_SEP}",
            lyt.obstacles.len()
        ),
        "obstaclecount".into(),
    )?;
    for obstacle in &lyt.obstacles {
        validate_name_token("obstacle.model", &obstacle.model)?;
        write_cp1252(
            writer,
            &format!(
                "{LYT_INDENT}{LYT_INDENT}{} {} {} {}{LYT_LINE_SEP}",
                obstacle.model,
                fmt_f32(obstacle.position.x),
                fmt_f32(obstacle.position.y),
                fmt_f32(obstacle.position.z)
            ),
            format!("obstacle `{}`", obstacle.model),
        )?;
    }

    write_cp1252(
        writer,
        &format!(
            "{LYT_INDENT}doorhookcount {}{LYT_LINE_SEP}",
            lyt.doorhooks.len()
        ),
        "doorhookcount".into(),
    )?;
    for doorhook in &lyt.doorhooks {
        validate_name_token("doorhook.room", &doorhook.room)?;
        validate_name_token("doorhook.door", &doorhook.door)?;
        write_cp1252(
            writer,
            &format!(
                "{LYT_INDENT}{LYT_INDENT}{} {} 0 {} {} {} {} {} {} {}{LYT_LINE_SEP}",
                doorhook.room,
                doorhook.door,
                fmt_f32(doorhook.position.x),
                fmt_f32(doorhook.position.y),
                fmt_f32(doorhook.position.z),
                fmt_f32(doorhook.orientation.x),
                fmt_f32(doorhook.orientation.y),
                fmt_f32(doorhook.orientation.z),
                fmt_f32(doorhook.orientation.w)
            ),
            format!("doorhook `{}`/`{}`", doorhook.room, doorhook.door),
        )?;
    }

    write_cp1252(writer, "donelayout", "footer".into())?;
    Ok(())
}

/// Serializes a LYT layout to bytes.
///
/// # Errors
///
/// [`LytError::InvalidName`] and [`LytError::TextEncoding`] on the terms
/// [`write_lyt`] gives. The `Vec` target has no I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(lyt)))]
pub fn write_lyt_to_vec(lyt: &Lyt) -> Result<Vec<u8>, LytError> {
    let mut cursor = Cursor::new(Vec::new());
    write_lyt(&mut cursor, lyt)?;
    Ok(cursor.into_inner())
}

fn validate_name_token(field: &'static str, value: &str) -> Result<(), LytError> {
    if value.is_empty() || value.chars().any(char::is_whitespace) {
        return Err(LytError::InvalidName {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

/// Formats an f32 for LYT output, ensuring at least one decimal place.
///
/// Rust's `Display` for f32 uses the shortest round-trip representation, which
/// drops the decimal for whole numbers (`0.0` -> `"0"`).
///
/// Ghidra evidence (`CLYT::LoadLayout` `0x005de900`): the engine parses floats with
/// plain `%f` (C sscanf), which accepts any valid decimal representation including
/// `"0"` and `"100"`. The `.0` suffix is therefore **not required for engine
/// compatibility**. It is appended anyway to match vanilla Aurora Toolset
/// output (`"0.0"`, `"100.0"`, `"3688.0"` observed in game LYT files).
fn fmt_f32(v: f32) -> String {
    let s = format!("{v}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

fn write_cp1252<W: Write>(writer: &mut W, text: &str, context: String) -> Result<(), LytError> {
    binary::write_cp1252(writer, text, context, |context, source| {
        LytError::TextEncoding { context, source }
    })
}
