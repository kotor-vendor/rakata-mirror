//! LYT ASCII reader and writer.
//!
//! LYT (layout) resources describe room placement and optional track/obstacle
//! props for a module.
//!
//! ## Format Layout
//! ```text
//! beginlayout
//!   roomcount <N>
//!     <room_model> <x> <y> <z>
//!   trackcount <N>
//!     <track_model> <x> <y> <z>
//!   obstaclecount <N>
//!     <obstacle_model> <x> <y> <z>
//!   doorhookcount <N>
//!     <room_name> <door_name> <reserved> <x> <y> <z> <qx> <qy> <qz> <qw>
//! donelayout
//! ```
//!
//! The parser ignores non-section lines (such as comments and dependency
//! metadata) and only consumes known count sections.
//! Text is decoded/encoded as Windows-1252.

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use rakata_core::{decode_text_strict, DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{self, DecodeBinary, EncodeBinary};

const LYT_LINE_SEP: &str = "\r\n";
const LYT_INDENT: &str = "   ";

/// In-memory LYT layout.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lyt {
    /// Room entries.
    pub rooms: Vec<LytRoom>,
    /// Track entries.
    pub tracks: Vec<LytTrack>,
    /// Obstacle entries.
    pub obstacles: Vec<LytObstacle>,
    /// Door-hook entries.
    pub doorhooks: Vec<LytDoorHook>,
}

impl Lyt {
    /// Creates an empty layout.
    pub fn new() -> Self {
        Self::default()
    }
}

impl DecodeBinary for Lyt {
    type Error = LytError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_lyt_from_bytes(bytes)
    }
}

impl EncodeBinary for Lyt {
    type Error = LytError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_lyt_to_vec(self)
    }
}

/// One room entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytRoom {
    /// Room model name.
    pub model: String,
    /// Room world position.
    pub position: Vec3,
}

/// One track entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytTrack {
    /// Track model name.
    pub model: String,
    /// Track world position.
    pub position: Vec3,
}

/// One obstacle entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytObstacle {
    /// Obstacle model name.
    pub model: String,
    /// Obstacle world position.
    pub position: Vec3,
}

/// One door-hook entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytDoorHook {
    /// Room name associated with this hook.
    pub room: String,
    /// Door identifier within the room.
    pub door: String,
    /// Door world position.
    pub position: Vec3,
    /// Door orientation quaternion.
    pub orientation: Quaternion,
}

/// Three-dimensional vector value used by LYT entries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
}

impl Vec3 {
    /// Creates a new 3D vector.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

/// Quaternion value used by LYT door-hook orientation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
    /// W component.
    pub w: f32,
}

impl Quaternion {
    /// Creates a new quaternion.
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
}

/// Errors produced while parsing or serializing LYT ASCII data.
#[derive(Debug, Error)]
pub enum LytError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Text content is malformed.
    #[error("invalid LYT data: {0}")]
    InvalidData(String),
    /// Text cannot be represented in Windows-1252 output.
    #[error("LYT text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Value context.
        context: String,
        /// Encoding error details.
        #[source]
        source: EncodeTextError,
    },
    /// Input bytes could not be decoded losslessly as Windows-1252.
    #[error("LYT text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Value context.
        context: String,
        /// Decoding error details.
        #[source]
        source: DecodeTextError,
    },
    /// A name token contains disallowed whitespace.
    #[error("invalid LYT {field} token `{value}` (whitespace is not allowed)")]
    InvalidName {
        /// Field context.
        field: &'static str,
        /// Invalid name value.
        value: String,
    },
}

/// Reads a LYT layout from a reader.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_lyt<R: Read>(reader: &mut R) -> Result<Lyt, LytError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_lyt_from_bytes(&bytes)
}

/// Reads a LYT layout from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_lyt_from_bytes(bytes: &[u8]) -> Result<Lyt, LytError> {
    let text = decode_text_strict(bytes, TextEncoding::Windows1252).map_err(|source| {
        LytError::TextDecoding {
            context: "LYT payload".into(),
            source,
        }
    })?;
    let lines: Vec<&str> = text.lines().collect();

    let mut lyt = Lyt::new();
    let mut line_index = 0usize;
    while line_index < lines.len() {
        let line = lines[line_index];
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            line_index += 1;
            continue;
        }

        match tokens[0] {
            "roomcount" => {
                let count = parse_count(&tokens, line_index, "roomcount")?;
                line_index += 1;
                for item_index in 0..count {
                    let entry_line = next_required_line(&lines, line_index, "room", item_index)?;
                    lyt.rooms.push(parse_room_line(entry_line, line_index)?);
                    line_index += 1;
                }
            }
            "trackcount" => {
                let count = parse_count(&tokens, line_index, "trackcount")?;
                line_index += 1;
                for item_index in 0..count {
                    let entry_line = next_required_line(&lines, line_index, "track", item_index)?;
                    lyt.tracks.push(parse_track_line(entry_line, line_index)?);
                    line_index += 1;
                }
            }
            "obstaclecount" => {
                let count = parse_count(&tokens, line_index, "obstaclecount")?;
                line_index += 1;
                for item_index in 0..count {
                    let entry_line =
                        next_required_line(&lines, line_index, "obstacle", item_index)?;
                    lyt.obstacles
                        .push(parse_obstacle_line(entry_line, line_index)?);
                    line_index += 1;
                }
            }
            "doorhookcount" => {
                let count = parse_count(&tokens, line_index, "doorhookcount")?;
                line_index += 1;
                for item_index in 0..count {
                    let entry_line =
                        next_required_line(&lines, line_index, "doorhook", item_index)?;
                    lyt.doorhooks
                        .push(parse_doorhook_line(entry_line, line_index)?);
                    line_index += 1;
                }
            }
            _ => {
                line_index += 1;
            }
        }
    }

    Ok(lyt)
}

/// Writes a LYT layout to a writer.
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
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(lyt)))]
pub fn write_lyt_to_vec(lyt: &Lyt) -> Result<Vec<u8>, LytError> {
    let mut cursor = Cursor::new(Vec::new());
    write_lyt(&mut cursor, lyt)?;
    Ok(cursor.into_inner())
}

fn parse_count(tokens: &[&str], line_index: usize, key: &'static str) -> Result<usize, LytError> {
    let count_token = tokens.get(1).ok_or_else(|| {
        LytError::InvalidData(format!("line {} missing {key} value", line_index + 1))
    })?;
    count_token.parse::<usize>().map_err(|_| {
        LytError::InvalidData(format!(
            "line {} has invalid {key} value `{count_token}`",
            line_index + 1
        ))
    })
}

fn next_required_line<'a>(
    lines: &'a [&str],
    line_index: usize,
    section: &'static str,
    item_index: usize,
) -> Result<&'a str, LytError> {
    lines.get(line_index).copied().ok_or_else(|| {
        LytError::InvalidData(format!(
            "missing {section} line {} declared by count",
            item_index + 1
        ))
    })
}

fn parse_room_line(line: &str, line_index: usize) -> Result<LytRoom, LytError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 4 {
        return Err(LytError::InvalidData(format!(
            "line {} has invalid room entry",
            line_index + 1
        )));
    }
    Ok(LytRoom {
        model: tokens[0].to_string(),
        position: Vec3::new(
            parse_f32(tokens[1], line_index, "room.x")?,
            parse_f32(tokens[2], line_index, "room.y")?,
            parse_f32(tokens[3], line_index, "room.z")?,
        ),
    })
}

fn parse_track_line(line: &str, line_index: usize) -> Result<LytTrack, LytError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 4 {
        return Err(LytError::InvalidData(format!(
            "line {} has invalid track entry",
            line_index + 1
        )));
    }
    Ok(LytTrack {
        model: tokens[0].to_string(),
        position: Vec3::new(
            parse_f32(tokens[1], line_index, "track.x")?,
            parse_f32(tokens[2], line_index, "track.y")?,
            parse_f32(tokens[3], line_index, "track.z")?,
        ),
    })
}

fn parse_obstacle_line(line: &str, line_index: usize) -> Result<LytObstacle, LytError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 4 {
        return Err(LytError::InvalidData(format!(
            "line {} has invalid obstacle entry",
            line_index + 1
        )));
    }
    Ok(LytObstacle {
        model: tokens[0].to_string(),
        position: Vec3::new(
            parse_f32(tokens[1], line_index, "obstacle.x")?,
            parse_f32(tokens[2], line_index, "obstacle.y")?,
            parse_f32(tokens[3], line_index, "obstacle.z")?,
        ),
    })
}

fn parse_doorhook_line(line: &str, line_index: usize) -> Result<LytDoorHook, LytError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 10 {
        return Err(LytError::InvalidData(format!(
            "line {} has invalid doorhook entry",
            line_index + 1
        )));
    }

    Ok(LytDoorHook {
        room: tokens[0].to_string(),
        door: tokens[1].to_string(),
        position: Vec3::new(
            parse_f32(tokens[3], line_index, "doorhook.x")?,
            parse_f32(tokens[4], line_index, "doorhook.y")?,
            parse_f32(tokens[5], line_index, "doorhook.z")?,
        ),
        orientation: Quaternion::new(
            parse_f32(tokens[6], line_index, "doorhook.qx")?,
            parse_f32(tokens[7], line_index, "doorhook.qy")?,
            parse_f32(tokens[8], line_index, "doorhook.qz")?,
            parse_f32(tokens[9], line_index, "doorhook.qw")?,
        ),
    })
}

fn parse_f32(token: &str, line_index: usize, field: &'static str) -> Result<f32, LytError> {
    token.parse::<f32>().map_err(|_| {
        LytError::InvalidData(format!(
            "line {} has invalid {field} value `{token}`",
            line_index + 1
        ))
    })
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
/// drops the decimal for whole numbers (`0.0` → `"0"`).
///
/// Ghidra evidence (`CLYT::LoadLayout` `0x005de900`): the engine parses floats with
/// plain `%f` (C sscanf), which accepts any valid decimal representation including
/// `"0"` and `"100"`. The `.0` suffix is therefore **not required for engine
/// compatibility**. We append it anyway to match vanilla Aurora Toolset output
/// conventions (`"0.0"`, `"100.0"`, `"3688.0"` observed in game LYT files).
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

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic game-format fixture: mimics NWNmax exporter output (preamble lines,
    // irregular whitespace) but uses invented resrefs — no real game data.
    const GAME_FORMAT_LYT: &[u8] = include_bytes!("../../../fixtures/test_lyt_vanilla.lyt");
    // Synthetic corrupted fixture: roomcount declares 5 rooms but only 2 are present.
    const CORRUPTED_LYT: &[u8] = include_bytes!("../../../fixtures/test_corrupted.lyt");

    #[test]
    fn parses_game_format_lyt_fixture() {
        let lyt = read_lyt_from_bytes(GAME_FORMAT_LYT).expect("fixture should parse");
        assert_eq!(lyt.rooms.len(), 2);
        assert_eq!(lyt.rooms[0].model, "syn_room_01a");
        assert_eq!(lyt.rooms[0].position, Vec3::new(100.0, 100.0, 0.0));
        assert_eq!(lyt.tracks.len(), 2);
        assert_eq!(lyt.tracks[1].model, "syn_mgt02");
        assert_eq!(lyt.obstacles.len(), 2);
        assert_eq!(lyt.obstacles[0].position, Vec3::new(103.309, 3691.61, 0.0));
        assert_eq!(lyt.doorhooks.len(), 2);
        assert_eq!(lyt.doorhooks[0].room, "syn_room_01a");
        assert_eq!(lyt.doorhooks[0].door, "door_01");
        let approx_sqrt_half: f32 = "0.707107".parse().expect("valid float");
        assert_eq!(
            lyt.doorhooks[0].orientation,
            Quaternion::new(approx_sqrt_half, 0.0, 0.0, -approx_sqrt_half)
        );
    }

    #[test]
    fn roundtrip_synthetic_lyt() {
        let mut lyt = Lyt::new();
        lyt.rooms.push(LytRoom {
            model: "room_a".into(),
            position: Vec3::new(1.0, 2.0, 3.0),
        });
        lyt.tracks.push(LytTrack {
            model: "track_a".into(),
            position: Vec3::new(4.0, 5.0, 6.0),
        });
        lyt.obstacles.push(LytObstacle {
            model: "obs_a".into(),
            position: Vec3::new(7.0, 8.0, 9.0),
        });
        lyt.doorhooks.push(LytDoorHook {
            room: "room_a".into(),
            door: "door_00".into(),
            position: Vec3::new(10.0, 11.0, 12.0),
            orientation: Quaternion::new(0.0, 0.0, 0.0, 1.0),
        });

        let bytes = write_lyt_to_vec(&lyt).expect("write should succeed");
        let parsed = read_lyt_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, lyt);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_lyt() {
        let mut lyt = Lyt::new();
        lyt.rooms.push(LytRoom {
            model: "room_a".into(),
            position: Vec3::new(1.0, 2.0, 3.0),
        });
        lyt.doorhooks.push(LytDoorHook {
            room: "room_a".into(),
            door: "door_00".into(),
            position: Vec3::new(4.0, 5.0, 6.0),
            orientation: Quaternion::new(0.0, 0.0, 0.0, 1.0),
        });

        let first = write_lyt_to_vec(&lyt).expect("first write should succeed");
        let second = write_lyt_to_vec(&lyt).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_lyt_from_bytes(GAME_FORMAT_LYT).expect("read should succeed");
        let bytes = write_lyt_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_lyt_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn rejects_corrupted_lyt_fixture() {
        let err = read_lyt_from_bytes(CORRUPTED_LYT).expect_err("must fail");
        assert!(matches!(err, LytError::InvalidData(_)));
    }

    #[test]
    fn rejects_truncated_layout_section() {
        let bytes = b"beginlayout\r\nroomcount 1\r\n";
        let err = read_lyt_from_bytes(bytes).expect_err("must fail");
        assert!(matches!(err, LytError::InvalidData(_)));
    }

    #[test]
    fn writer_rejects_whitespace_in_name_tokens() {
        let mut lyt = Lyt::new();
        lyt.rooms.push(LytRoom {
            model: "bad name".into(),
            position: Vec3::new(0.0, 0.0, 0.0),
        });
        let err = write_lyt_to_vec(&lyt).expect_err("must fail");
        assert!(matches!(err, LytError::InvalidName { .. }));
    }

    #[test]
    fn parser_accepts_windows_1252_non_utf8_bytes() {
        let bytes = b"beginlayout\nroomcount 1\nmod\xe9l 1 2 3\ntrackcount 0\nobstaclecount 0\ndoorhookcount 0\ndonelayout\n";
        let lyt = read_lyt_from_bytes(bytes).expect("must parse");
        assert_eq!(lyt.rooms.len(), 1);
        assert_eq!(lyt.rooms[0].model, "mod\u{e9}l");
    }

    #[test]
    fn writer_rejects_unencodable_text() {
        let mut lyt = Lyt::new();
        lyt.rooms.push(LytRoom {
            model: "emoji_😀".into(),
            position: Vec3::new(0.0, 0.0, 0.0),
        });
        let err = write_lyt_to_vec(&lyt).expect_err("must fail");
        assert!(matches!(err, LytError::TextEncoding { .. }));
    }
}
