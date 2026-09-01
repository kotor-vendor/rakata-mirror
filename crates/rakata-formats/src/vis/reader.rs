//! VIS ASCII reader.

use std::io::Read;

use rakata_core::{decode_text_strict, TextEncoding};

use super::{canonical_room, Vis, VisError};

/// Reads a VIS graph from a reader.
///
/// # Errors
///
/// [`VisBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_vis_from_bytes`] reports for the bytes it collected.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_vis<R: Read>(reader: &mut R) -> Result<Vis, VisError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_vis_from_bytes(&bytes)
}

/// Reads a VIS graph from bytes.
///
/// # Errors
///
/// [`VisBinaryError::InvalidData`] when a line is not the room-and-count
/// grammar, and [`VisBinaryError::InvalidRoom`] when a visible-room name is
/// malformed. VIS is a text format with no header, so there is no magic to
/// reject: bytes that are not a VIS fail on their first line instead.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_vis_from_bytes(bytes: &[u8]) -> Result<Vis, VisError> {
    let text = decode_text_strict(bytes, TextEncoding::Windows1252).map_err(|source| {
        VisError::TextDecoding {
            context: "VIS payload".into(),
            source,
        }
    })?;
    let lines: Vec<&str> = text.lines().collect();

    let mut vis = Vis::new();
    let mut pairs: Vec<(String, String)> = Vec::new();

    let mut line_index = 0usize;
    while line_index < lines.len() {
        let line = lines[line_index];
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            line_index += 1;
            continue;
        }

        if tokens.len() >= 2 && tokens[1].starts_with('V') {
            line_index += 1;
            continue;
        }

        let observer = canonical_room(tokens[0]);
        let count_token = tokens.get(1).ok_or_else(|| {
            VisError::InvalidData(format!(
                "line {} missing child count for room `{observer}`",
                line_index + 1
            ))
        })?;
        let child_count = count_token.parse::<usize>().map_err(|_| {
            VisError::InvalidData(format!(
                "line {} has invalid child count `{count_token}` for room `{observer}`",
                line_index + 1
            ))
        })?;

        vis.add_room(&observer);
        line_index += 1;

        for child_index in 0..child_count {
            let child_line = lines.get(line_index).ok_or_else(|| {
                VisError::InvalidData(format!(
                    "missing child line {} for observer `{observer}`",
                    child_index + 1
                ))
            })?;
            let child_tokens: Vec<&str> = child_line.split_whitespace().collect();
            if child_tokens.is_empty() {
                return Err(VisError::InvalidData(format!(
                    "line {} missing child room name for observer `{observer}`",
                    line_index + 1
                )));
            }
            let child = canonical_room(child_tokens[0]);
            pairs.push((observer.clone(), child));
            line_index += 1;
        }
    }

    for (observer, child) in pairs {
        vis.add_room(&observer);
        vis.add_room(&child);
        vis.set_visible(&observer, &child, true)?;
    }

    Ok(vis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vis::write_vis_to_vec;

    const TEST_VIS: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.vis"
    ));
    const CORRUPTED_VIS: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test_corrupted.vis"
    ));

    #[test]
    fn parses_vis_fixture() {
        let vis = read_vis_from_bytes(TEST_VIS).expect("fixture should parse");

        assert!(vis.get_visible("room_01", "room_02").expect("room exists"));
        assert!(vis.get_visible("room_01", "room_03").expect("room exists"));
        assert!(vis.get_visible("room_01", "room_04").expect("room exists"));

        assert!(vis.get_visible("room_02", "room_01").expect("room exists"));
        assert!(!vis.get_visible("room_02", "room_03").expect("room exists"));
        assert!(!vis.get_visible("room_02", "room_04").expect("room exists"));

        assert!(vis.get_visible("room_03", "room_01").expect("room exists"));
        assert!(vis.get_visible("room_03", "room_04").expect("room exists"));
        assert!(!vis.get_visible("room_03", "room_02").expect("room exists"));

        assert!(vis.get_visible("room_04", "room_01").expect("room exists"));
        assert!(vis.get_visible("room_04", "room_03").expect("room exists"));
        assert!(!vis.get_visible("room_04", "room_02").expect("room exists"));
    }

    #[test]
    fn roundtrip_synthetic_vis() {
        let mut vis = Vis::new();
        vis.add_room("room_a");
        vis.add_room("room_b");
        vis.add_room("room_c");
        vis.set_visible("room_a", "room_b", true)
            .expect("rooms exist");
        vis.set_visible("room_a", "room_c", true)
            .expect("rooms exist");
        vis.set_visible("room_b", "room_a", true)
            .expect("rooms exist");

        let bytes = write_vis_to_vec(&vis).expect("write should succeed");
        let parsed = read_vis_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, vis);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_vis() {
        let mut vis = Vis::new();
        vis.add_room("room_a");
        vis.add_room("room_b");
        vis.set_visible("room_a", "room_b", true)
            .expect("rooms exist");

        let first = write_vis_to_vec(&vis).expect("first write should succeed");
        let second = write_vis_to_vec(&vis).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_vis_from_bytes(TEST_VIS).expect("fixture should parse");
        let bytes = write_vis_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_vis_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn rejects_corrupted_vis_fixture() {
        let err = read_vis_from_bytes(CORRUPTED_VIS).expect_err("must fail");
        assert!(matches!(err, VisError::InvalidData(_)));
    }

    #[test]
    fn rejects_truncated_child_list() {
        let bytes = b"room_01 1\n";
        let err = read_vis_from_bytes(bytes).expect_err("must fail");
        assert!(matches!(err, VisError::InvalidData(_)));
    }

    #[test]
    fn parser_skips_version_header_lines() {
        let bytes = b"room_01 V3.28\nroom_01 1\n  room_02\n";
        let vis = read_vis_from_bytes(bytes).expect("should parse");
        assert!(vis.room_exists("room_01"));
        assert!(vis.room_exists("room_02"));
        assert!(vis.get_visible("room_01", "room_02").expect("rooms exist"));
    }

    #[test]
    fn set_visible_rejects_unknown_rooms() {
        let mut vis = Vis::new();
        vis.add_room("room_01");
        let err = vis
            .set_visible("room_01", "room_02", true)
            .expect_err("must fail");
        assert!(matches!(err, VisError::MissingRoom(_)));
    }

    #[test]
    fn parser_accepts_windows_1252_non_utf8_bytes() {
        let bytes = b"sall\xe9_01 1\n  room_02\n";
        let vis = read_vis_from_bytes(bytes).expect("must parse");
        assert!(vis.room_exists("sall\u{e9}_01"));
        assert!(vis.room_exists("room_02"));
        assert!(vis
            .get_visible("sall\u{e9}_01", "room_02")
            .expect("rooms exist"));
    }

    #[test]
    fn writer_rejects_unencodable_text() {
        let mut vis = Vis::new();
        vis.add_room("room_01");
        vis.add_room("room_\u{1f600}");
        vis.set_visible("room_01", "room_\u{1f600}", true)
            .expect("rooms exist");
        let err = write_vis_to_vec(&vis).expect_err("must fail");
        assert!(matches!(err, VisError::TextEncoding { .. }));
    }
}
