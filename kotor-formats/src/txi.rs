//! TXI ASCII reader and writer.
//!
//! TXI (texture info) resources are line-based text sidecars for texture
//! resources. Each directive is a command followed by optional arguments.
//!
//! ## Format Layout
//! ```text
//! <command> <args...>
//! <command> <args...>
//! upperleftcoords <count>
//!   <u> <v> <w>
//!   ...
//! lowerrightcoords <count>
//!   <u> <v> <w>
//!   ...
//! ```
//!
//! Empty lines are ignored. Commands are treated case-insensitively and are
//! normalized to lowercase in-memory.
//! Text is decoded/encoded as Windows-1252.

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use kotor_core::{decode_text_strict, encode_text, DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{DecodeBinary, EncodeBinary};

const UPPER_LEFT_COORDS_COMMAND: &str = "upperleftcoords";
const LOWER_RIGHT_COORDS_COMMAND: &str = "lowerrightcoords";
const DECAL1_ALIAS: &str = "decal1";
const DECAL_COMMAND: &str = "decal";

/// One TXI UV coordinate entry.
#[derive(Debug, Clone, PartialEq)]
pub struct TxiCoordinate {
    /// First coordinate component.
    pub u: f32,
    /// Second coordinate component.
    pub v: f32,
    /// Third coordinate component (often 0).
    pub w: i32,
}

/// One TXI command with optional argument payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxiDirective {
    /// Lowercase command token.
    pub command: String,
    /// Raw argument text after the first whitespace separator.
    pub arguments: String,
}

/// One TXI coordinate block command.
#[derive(Debug, Clone, PartialEq)]
pub struct TxiCoordinateBlock {
    /// Lowercase command token (`upperleftcoords` or `lowerrightcoords`).
    pub command: String,
    /// Count declared on the command line.
    pub declared_count: usize,
    /// Parsed coordinate rows.
    pub coordinates: Vec<TxiCoordinate>,
}

/// One ordered TXI entry.
#[derive(Debug, Clone, PartialEq)]
pub enum TxiEntry {
    /// A plain command line.
    Directive(TxiDirective),
    /// A coordinate block command plus zero or more parsed rows.
    CoordinateBlock(TxiCoordinateBlock),
}

/// In-memory TXI container.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Txi {
    /// Ordered entries as parsed or appended.
    pub entries: Vec<TxiEntry>,
}

impl Txi {
    /// Creates an empty TXI container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a plain command entry.
    pub fn push_directive(
        &mut self,
        command: impl Into<String>,
        arguments: impl Into<String>,
    ) -> &mut Self {
        self.entries.push(TxiEntry::Directive(TxiDirective {
            command: canonical_command(&command.into()),
            arguments: arguments.into(),
        }));
        self
    }

    /// Appends a coordinate block entry.
    pub fn push_coordinate_block(
        &mut self,
        command: impl Into<String>,
        declared_count: usize,
        coordinates: Vec<TxiCoordinate>,
    ) -> &mut Self {
        self.entries
            .push(TxiEntry::CoordinateBlock(TxiCoordinateBlock {
                command: canonical_command(&command.into()),
                declared_count,
                coordinates,
            }));
        self
    }
}

impl DecodeBinary for Txi {
    type Error = TxiError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_txi_from_bytes(bytes)
    }
}

impl EncodeBinary for Txi {
    type Error = TxiError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_txi_to_vec(self)
    }
}

/// Errors produced while parsing or serializing TXI text data.
#[derive(Debug, Error)]
pub enum TxiError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// TXI text is structurally invalid.
    #[error("invalid TXI data: {0}")]
    InvalidData(String),
    /// Text cannot be represented in Windows-1252 output.
    #[error("TXI text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Value context.
        context: String,
        /// Encoding error details.
        #[source]
        source: EncodeTextError,
    },
    /// Input bytes could not be decoded losslessly as Windows-1252.
    #[error("TXI text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Value context.
        context: String,
        /// Decoding error details.
        #[source]
        source: DecodeTextError,
    },
}

/// Reads TXI data from a reader.
pub fn read_txi<R: Read>(reader: &mut R) -> Result<Txi, TxiError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_txi_from_bytes(&bytes)
}

/// Reads TXI data from bytes.
pub fn read_txi_from_bytes(bytes: &[u8]) -> Result<Txi, TxiError> {
    let text = decode_text_strict(bytes, TextEncoding::Windows1252).map_err(|source| {
        TxiError::TextDecoding {
            context: "TXI payload".into(),
            source,
        }
    })?;
    let lines: Vec<&str> = text.lines().collect();
    let mut entries = Vec::new();

    let mut line_index = 0usize;
    while line_index < lines.len() {
        let raw_line = lines[line_index];
        let parsed_line = raw_line.trim();
        if parsed_line.is_empty() {
            line_index += 1;
            continue;
        }

        let (raw_command, raw_args) = split_command_arguments(parsed_line);
        let command = canonical_command(raw_command);
        let mut arguments = raw_args.to_string();
        if raw_command.eq_ignore_ascii_case(DECAL1_ALIAS) && arguments.is_empty() {
            arguments = "1".into();
        }

        if is_coordinate_block_command(&command) {
            let declared_count = match arguments.parse::<usize>() {
                Ok(value) => value,
                Err(_) => {
                    return Err(TxiError::InvalidData(format!(
                        "line {} has invalid coordinate count `{arguments}` for `{command}`",
                        line_index + 1
                    )));
                }
            };
            line_index += 1;

            let mut coordinates = Vec::new();
            let mut consumed_coords = 0usize;
            while line_index < lines.len() && consumed_coords < declared_count {
                let coordinate_line = lines[line_index].trim();
                if coordinate_line.is_empty() {
                    line_index += 1;
                    continue;
                }

                let (candidate_command, _) = split_command_arguments(coordinate_line);
                if is_known_command(candidate_command) {
                    break;
                }

                if let Some(coordinate) = parse_coordinate_line(coordinate_line) {
                    coordinates.push(coordinate);
                    consumed_coords += 1;
                    line_index += 1;
                    continue;
                }

                break;
            }

            entries.push(TxiEntry::CoordinateBlock(TxiCoordinateBlock {
                command,
                declared_count,
                coordinates,
            }));
            continue;
        }

        entries.push(TxiEntry::Directive(TxiDirective { command, arguments }));
        line_index += 1;
    }

    Ok(Txi { entries })
}

/// Writes TXI data to a writer.
pub fn write_txi<W: Write>(writer: &mut W, txi: &Txi) -> Result<(), TxiError> {
    let mut lines = Vec::new();

    for entry in &txi.entries {
        match entry {
            TxiEntry::Directive(directive) => {
                let command = canonical_command(&directive.command);
                if directive.arguments.is_empty() {
                    lines.push(command);
                } else {
                    lines.push(format!("{command} {}", directive.arguments));
                }
            }
            TxiEntry::CoordinateBlock(block) => {
                let command = canonical_command(&block.command);
                let declared_count = block.declared_count;
                lines.push(format!("{command} {declared_count}"));
                for coordinate in &block.coordinates {
                    lines.push(format!(
                        "{} {} {}",
                        coordinate.u, coordinate.v, coordinate.w
                    ));
                }
            }
        }
    }

    let text = lines.join("\n");
    write_cp1252(writer, &text, "TXI payload".into())
}

/// Serializes TXI data to bytes.
pub fn write_txi_to_vec(txi: &Txi) -> Result<Vec<u8>, TxiError> {
    let mut cursor = Cursor::new(Vec::new());
    write_txi(&mut cursor, txi)?;
    Ok(cursor.into_inner())
}

fn split_command_arguments(line: &str) -> (&str, &str) {
    if let Some((command, arguments)) = line.split_once(char::is_whitespace) {
        (command.trim(), arguments.trim())
    } else {
        (line.trim(), "")
    }
}

fn canonical_command(command: &str) -> String {
    let lower = command.trim().to_ascii_lowercase();
    if lower == DECAL1_ALIAS {
        DECAL_COMMAND.to_string()
    } else {
        lower
    }
}

fn is_coordinate_block_command(command: &str) -> bool {
    let command = canonical_command(command);
    command == UPPER_LEFT_COORDS_COMMAND || command == LOWER_RIGHT_COORDS_COMMAND
}

fn is_known_command(command: &str) -> bool {
    let command = canonical_command(command);
    matches!(
        command.as_str(),
        "alphamean"
            | "arturoheight"
            | "arturowidth"
            | "baselineheight"
            | "blending"
            | "bumpmapscaling"
            | "bumpmaptexture"
            | "bumpyshinytexture"
            | "candownsample"
            | "caretindent"
            | "channelscale"
            | "channeltranslate"
            | "clamp"
            | "codepage"
            | "cols"
            | "compresstexture"
            | "controllerscript"
            | "cube"
            | "decal"
            | "defaultbpp"
            | "defaultheight"
            | "defaultwidth"
            | "distort"
            | "distortangle"
            | "distortionamplitude"
            | "downsamplefactor"
            | "downsamplemax"
            | "downsamplemin"
            | "envmaptexture"
            | "filerange"
            | "filter"
            | "fontheight"
            | "fontwidth"
            | "fps"
            | "isbumpmap"
            | "isdiffusebumpmap"
            | "islightmap"
            | "isspecularbumpmap"
            | "lowerrightcoords"
            | "maxsizehq"
            | "maxsizelq"
            | "minsizehq"
            | "minsizelq"
            | "mipmap"
            | "numchars"
            | "numcharspersheet"
            | "numx"
            | "numy"
            | "ondemand"
            | "priority"
            | "proceduretype"
            | "rows"
            | "spacingb"
            | "spacingr"
            | "speed"
            | "temporary"
            | "texturewidth"
            | "unique"
            | "upperleftcoords"
            | "wateralpha"
            | "waterheight"
            | "waterwidth"
            | "xbox_downsample"
            | "isdoublebyte"
            | "dbmapping"
    )
}

fn parse_coordinate_line(line: &str) -> Option<TxiCoordinate> {
    let mut parts = line.split_whitespace();
    let u = parts.next()?.parse::<f32>().ok()?;
    let v = parts.next()?.parse::<f32>().ok()?;
    let w = parts.next()?.parse::<i32>().ok()?;
    Some(TxiCoordinate { u, v, w })
}

fn write_cp1252<W: Write>(writer: &mut W, text: &str, context: String) -> Result<(), TxiError> {
    let encoded = encode_text(text, TextEncoding::Windows1252)
        .map_err(|source| TxiError::TextEncoding { context, source })?;
    writer.write_all(&encoded)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_MENU_FONT_TXI: &[u8] = include_bytes!(
        "../../PyKotor/Libraries/PyKotor/tests/test_files/textures/lbl_menudarr.txi"
    );
    const PYKOTOR_CUBE_TXI: &[u8] = include_bytes!(
        "../../PyKotor/Libraries/PyKotor/tests/test_files/textures/cube/cm_506ond.txi"
    );

    #[test]
    fn parses_pykotor_fixture_txi() {
        let txi = read_txi_from_bytes(PYKOTOR_MENU_FONT_TXI).expect("fixture should parse");
        assert_eq!(txi.entries.len(), 2);
        assert!(matches!(
            &txi.entries[0],
            TxiEntry::Directive(TxiDirective { command, arguments }) if command == "mipmap" && arguments == "0"
        ));
    }

    #[test]
    fn parses_coordinate_blocks_and_preserves_declared_count() {
        let bytes = b"
            upperleftcoords 3
            0.0 0.0 0
            0.5 0.0 0
            lowerrightcoords 2
            1.0 1.0 0
        ";

        let txi = read_txi_from_bytes(bytes).expect("must parse");
        assert_eq!(txi.entries.len(), 2);

        match &txi.entries[0] {
            TxiEntry::CoordinateBlock(block) => {
                assert_eq!(block.command, UPPER_LEFT_COORDS_COMMAND);
                assert_eq!(block.declared_count, 3);
                assert_eq!(block.coordinates.len(), 2);
            }
            _ => panic!("expected coordinate block"),
        }

        match &txi.entries[1] {
            TxiEntry::CoordinateBlock(block) => {
                assert_eq!(block.command, LOWER_RIGHT_COORDS_COMMAND);
                assert_eq!(block.declared_count, 2);
                assert_eq!(block.coordinates.len(), 1);
            }
            _ => panic!("expected coordinate block"),
        }
    }

    #[test]
    fn parse_aliases_decal1_to_decal() {
        let txi = read_txi_from_bytes(b"decal1").expect("must parse");
        assert_eq!(txi.entries.len(), 1);
        assert!(matches!(
            &txi.entries[0],
            TxiEntry::Directive(TxiDirective { command, arguments }) if command == "decal" && arguments == "1"
        ));
    }

    #[test]
    fn parser_accepts_windows_1252_non_utf8_bytes() {
        let txi = read_txi_from_bytes(b"controllerscript caf\xe9").expect("must parse");
        assert!(matches!(
            &txi.entries[0],
            TxiEntry::Directive(TxiDirective { command, arguments })
                if command == "controllerscript" && arguments == "caf\u{e9}"
        ));
    }

    #[test]
    fn roundtrip_synthetic_txi() {
        let mut txi = Txi::new();
        txi.push_directive("mipmap", "0");
        txi.push_directive("cube", "1");
        txi.push_coordinate_block(
            "upperleftcoords",
            2,
            vec![
                TxiCoordinate {
                    u: 0.0,
                    v: 0.0,
                    w: 0,
                },
                TxiCoordinate {
                    u: 0.5,
                    v: 0.5,
                    w: 0,
                },
            ],
        );

        let bytes = write_txi_to_vec(&txi).expect("write should succeed");
        let parsed = read_txi_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, txi);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_txi() {
        let mut txi = Txi::new();
        txi.push_directive("mipmap", "0");
        txi.push_directive("decal1", "");
        txi.push_coordinate_block(
            "upperleftcoords",
            1,
            vec![TxiCoordinate {
                u: 0.0,
                v: 0.0,
                w: 0,
            }],
        );

        let first = write_txi_to_vec(&txi).expect("first write should succeed");
        let second = write_txi_to_vec(&txi).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_txi_from_bytes(PYKOTOR_CUBE_TXI).expect("fixture should parse");
        let bytes = write_txi_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_txi_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn writer_rejects_unencodable_text() {
        let mut txi = Txi::new();
        txi.push_directive("controllerscript", "emoji_😀");
        let err = write_txi_to_vec(&txi).expect_err("must fail");
        assert!(matches!(err, TxiError::TextEncoding { .. }));
    }

    #[test]
    fn rejects_malformed_coordinate_count() {
        let err = read_txi_from_bytes(b"upperleftcoords nope\n").expect_err("must fail");
        assert!(matches!(err, TxiError::InvalidData(_)));
    }
}
