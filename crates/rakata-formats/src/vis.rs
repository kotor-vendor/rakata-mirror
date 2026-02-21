//! VIS ASCII reader and writer.
//!
//! VIS (visibility) resources define which rooms are visible from each other
//! and are used for renderer culling decisions.
//!
//! ## Format Layout
//! ```text
//! <observer_room> <child_count>
//!   <visible_room>
//!   <visible_room>
//! <observer_room> <child_count>
//!   ...
//! ```
//!
//! Empty lines are ignored. Room names are treated case-insensitively and are
//! normalized to lowercase in-memory.
//! Text is decoded/encoded as Windows-1252.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use thiserror::Error;

use rakata_core::{decode_text_strict, DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// In-memory VIS graph.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Vis {
    visibility: BTreeMap<String, BTreeSet<String>>,
}

impl Vis {
    /// Creates an empty VIS graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all known rooms.
    pub fn all_rooms(&self) -> BTreeSet<String> {
        self.visibility.keys().cloned().collect()
    }

    /// Returns visibility edges keyed by observer room.
    pub fn visibility(&self) -> &BTreeMap<String, BTreeSet<String>> {
        &self.visibility
    }

    /// Returns `true` if `room` exists in the graph.
    pub fn room_exists(&self, room: &str) -> bool {
        self.visibility.contains_key(&canonical_room(room))
    }

    /// Adds a room if it does not already exist.
    pub fn add_room(&mut self, room: impl AsRef<str>) {
        let room = canonical_room(room.as_ref());
        self.visibility.entry(room).or_default();
    }

    /// Removes a room and all references to it.
    pub fn remove_room(&mut self, room: &str) {
        let room = canonical_room(room);
        self.visibility.remove(&room);
        for observed in self.visibility.values_mut() {
            observed.remove(&room);
        }
    }

    /// Renames a room and updates all references to it.
    pub fn rename_room(&mut self, old: &str, new: &str) -> Result<(), VisError> {
        let old = canonical_room(old);
        let new = canonical_room(new);
        if old == new {
            return Ok(());
        }
        let observed = self
            .visibility
            .remove(&old)
            .ok_or_else(|| VisError::MissingRoom(old.clone()))?;
        self.visibility.insert(new.clone(), observed);
        for room_observed in self.visibility.values_mut() {
            if room_observed.remove(&old) {
                room_observed.insert(new.clone());
            }
        }
        Ok(())
    }

    /// Sets visibility between two rooms.
    pub fn set_visible(
        &mut self,
        when_inside: &str,
        show: &str,
        visible: bool,
    ) -> Result<(), VisError> {
        let when_inside = canonical_room(when_inside);
        let show = canonical_room(show);

        if !self.visibility.contains_key(&when_inside) {
            return Err(VisError::MissingRoom(when_inside));
        }
        if !self.visibility.contains_key(&show) {
            return Err(VisError::MissingRoom(show));
        }

        if visible {
            self.visibility
                .entry(when_inside)
                .or_default()
                .insert(show.clone());
        } else if let Some(observed) = self.visibility.get_mut(&when_inside) {
            observed.remove(&show);
        }
        Ok(())
    }

    /// Returns whether one room is visible from another.
    pub fn get_visible(&self, when_inside: &str, show: &str) -> Result<bool, VisError> {
        let when_inside = canonical_room(when_inside);
        let show = canonical_room(show);
        let observed = self
            .visibility
            .get(&when_inside)
            .ok_or_else(|| VisError::MissingRoom(when_inside.clone()))?;
        if !self.visibility.contains_key(&show) {
            return Err(VisError::MissingRoom(show));
        }
        Ok(observed.contains(&show))
    }

    /// Marks all rooms visible from each other (excluding self-visibility).
    pub fn set_all_visible(&mut self) {
        let rooms: Vec<String> = self.visibility.keys().cloned().collect();
        for observer in &rooms {
            let observed = self.visibility.entry(observer.clone()).or_default();
            observed.clear();
            for room in &rooms {
                if room != observer {
                    observed.insert(room.clone());
                }
            }
        }
    }
}

impl DecodeBinary for Vis {
    type Error = VisError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_vis_from_bytes(bytes)
    }
}

impl EncodeBinary for Vis {
    type Error = VisError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_vis_to_vec(self)
    }
}

/// Errors produced while parsing or serializing VIS ASCII data.
#[derive(Debug, Error)]
pub enum VisError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Text content is malformed.
    #[error("invalid VIS data: {0}")]
    InvalidData(String),
    /// Text cannot be represented in Windows-1252 output.
    #[error("VIS text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Value context.
        context: String,
        /// Encoding error details.
        #[source]
        source: EncodeTextError,
    },
    /// Input bytes could not be decoded losslessly as Windows-1252.
    #[error("VIS text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Value context.
        context: String,
        /// Decoding error details.
        #[source]
        source: DecodeTextError,
    },
    /// A room referenced by an API call does not exist.
    #[error("VIS room `{0}` does not exist")]
    MissingRoom(String),
    /// A room token contains disallowed whitespace.
    #[error("invalid VIS room `{0}` (whitespace is not allowed)")]
    InvalidRoom(String),
}

/// Reads a VIS graph from a reader.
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

/// Writes a VIS graph to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, vis))
)]
pub fn write_vis<W: Write>(writer: &mut W, vis: &Vis) -> Result<(), VisError> {
    for (observer, observed) in &vis.visibility {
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
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(vis)))]
pub fn write_vis_to_vec(vis: &Vis) -> Result<Vec<u8>, VisError> {
    let mut cursor = Cursor::new(Vec::new());
    write_vis(&mut cursor, vis)?;
    Ok(cursor.into_inner())
}

fn canonical_room(room: &str) -> String {
    room.to_ascii_lowercase()
}

fn validate_room_token(room: &str) -> Result<(), VisError> {
    if room.is_empty() || room.chars().any(char::is_whitespace) {
        return Err(VisError::InvalidRoom(room.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_VIS: &[u8] = include_bytes!("../../../fixtures/test.vis");
    const PYKOTOR_TEST_CORRUPTED_VIS: &[u8] =
        include_bytes!("../../../fixtures/test_corrupted.vis");

    #[test]
    fn parses_pykotor_vis_fixture() {
        let vis = read_vis_from_bytes(PYKOTOR_TEST_VIS).expect("fixture should parse");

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
        let parsed = read_vis_from_bytes(PYKOTOR_TEST_VIS).expect("fixture should parse");
        let bytes = write_vis_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_vis_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn rejects_corrupted_vis_fixture() {
        let err = read_vis_from_bytes(PYKOTOR_TEST_CORRUPTED_VIS).expect_err("must fail");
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
        vis.add_room("room_😀");
        vis.set_visible("room_01", "room_😀", true)
            .expect("rooms exist");
        let err = write_vis_to_vec(&vis).expect_err("must fail");
        assert!(matches!(err, VisError::TextEncoding { .. }));
    }
}
