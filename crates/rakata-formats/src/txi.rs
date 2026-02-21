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
//! Empty lines are ignored. Commands are treated case-insensitively for parse
//! decisions. Policy-normalized mode normalizes command tokens in-memory;
//! source-preserving mode keeps original command spelling.
//! Text is decoded/encoded as Windows-1252.

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use rakata_core::{decode_text_strict, DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{self, DecodeBinary, EncodeBinary};

const UPPER_LEFT_COORDS_COMMAND: &str = "upperleftcoords";
const LOWER_RIGHT_COORDS_COMMAND: &str = "lowerrightcoords";
const DECAL1_ALIAS: &str = "decal1";
const DECAL_COMMAND: &str = "decal";

/// TXI command-token handling mode for parsing and serialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TxiCommandMode {
    /// Policy-default mode:
    /// - command tokens are normalized to lowercase,
    /// - `decal1` is normalized to `decal`.
    #[default]
    PolicyNormalized,
    /// Source-preserving mode:
    /// - command token spelling is retained as provided.
    ///
    /// Parsing still uses case-insensitive command recognition.
    SourcePreserving,
}

/// Reader options for TXI parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxiReadOptions {
    /// Command-token handling mode for parsed entries.
    pub command_mode: TxiCommandMode,
    /// Enables compatibility aliasing of `decal1` to `decal 1`.
    ///
    /// Native K1 TXI parse paths match `decal` but do not expose a `decal1`
    /// token in the observed string table. Keep this disabled by default.
    pub compatibility_decal1_alias: bool,
}

impl Default for TxiReadOptions {
    fn default() -> Self {
        Self {
            command_mode: TxiCommandMode::PolicyNormalized,
            compatibility_decal1_alias: false,
        }
    }
}

/// Writer options for TXI serialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxiWriteOptions {
    /// Command-token handling mode for emitted entries.
    pub command_mode: TxiCommandMode,
}

impl Default for TxiWriteOptions {
    fn default() -> Self {
        Self {
            command_mode: TxiCommandMode::PolicyNormalized,
        }
    }
}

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
    /// Command token.
    ///
    /// In policy-normalized mode this is lowercase-normalized.
    pub command: String,
    /// Raw argument text after the first whitespace separator.
    pub arguments: String,
}

/// One TXI coordinate block command.
#[derive(Debug, Clone, PartialEq)]
pub struct TxiCoordinateBlock {
    /// Command token (`upperleftcoords` or `lowerrightcoords` in
    /// policy-normalized mode).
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
            command: policy_normalize_command(&command.into()),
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
                command: policy_normalize_command(&command.into()),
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
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_txi<R: Read>(reader: &mut R) -> Result<Txi, TxiError> {
    read_txi_with_options(reader, TxiReadOptions::default())
}

/// Reads TXI data from a reader with explicit parse options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader, options))
)]
pub fn read_txi_with_options<R: Read>(
    reader: &mut R,
    options: TxiReadOptions,
) -> Result<Txi, TxiError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_txi_from_bytes_with_options(&bytes, options)
}

/// Reads TXI data from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_txi_from_bytes(bytes: &[u8]) -> Result<Txi, TxiError> {
    read_txi_from_bytes_with_options(bytes, TxiReadOptions::default())
}

/// Reads TXI data from bytes with explicit parse options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes, options), fields(bytes_len = bytes.len()))
)]
pub fn read_txi_from_bytes_with_options(
    bytes: &[u8],
    options: TxiReadOptions,
) -> Result<Txi, TxiError> {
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
        let mut normalized = policy_normalize_command(raw_command);
        let mut arguments = raw_args.to_string();
        if options.compatibility_decal1_alias
            && matches!(options.command_mode, TxiCommandMode::PolicyNormalized)
            && normalized == DECAL1_ALIAS
        {
            normalized = DECAL_COMMAND.to_string();
            if arguments.is_empty() {
                arguments = "1".into();
            }
        }
        let command = normalize_command(raw_command, normalized.as_str(), options.command_mode);

        if is_coordinate_block_command(&normalized) {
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

        if !is_known_command(&normalized) {
            crate::trace_warn!(
                command = normalized.as_str(),
                line = line_index + 1,
                "TXI: unrecognized command `{normalized}` (line {}); storing verbatim",
                line_index + 1
            );
        }
        entries.push(TxiEntry::Directive(TxiDirective { command, arguments }));
        line_index += 1;
    }

    Ok(Txi { entries })
}

/// Writes TXI data to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, txi))
)]
pub fn write_txi<W: Write>(writer: &mut W, txi: &Txi) -> Result<(), TxiError> {
    write_txi_with_options(writer, txi, TxiWriteOptions::default())
}

/// Writes TXI data to a writer with explicit serialization options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, txi, options))
)]
pub fn write_txi_with_options<W: Write>(
    writer: &mut W,
    txi: &Txi,
    options: TxiWriteOptions,
) -> Result<(), TxiError> {
    let mut lines = Vec::new();

    for entry in &txi.entries {
        match entry {
            TxiEntry::Directive(directive) => {
                let command = normalize_output_command(&directive.command, options.command_mode);
                if directive.arguments.is_empty() {
                    lines.push(command);
                } else {
                    lines.push(format!("{command} {}", directive.arguments));
                }
            }
            TxiEntry::CoordinateBlock(block) => {
                let command = normalize_output_command(&block.command, options.command_mode);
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

    // Each line is LF-terminated (not just LF-separated) to match vanilla TXI output.
    //
    // Ghidra evidence (`CAurTextureBasic::Init` `0x00422af0`, `getnextline_res` `0x0044be70`,
    // `getnextline_file` `0x0044be20`): both resource and file paths scan for `'\n'` as the
    // line boundary. `firstword` (`0x00463530`) also terminates on `'\r'`, so CRLF files are
    // tolerated, but LF is the canonical choice here (vanilla TXI files use LF).
    let text = lines.iter().map(|l| format!("{l}\n")).collect::<String>();
    binary::write_cp1252(writer, &text, "TXI payload".into(), |context, source| {
        TxiError::TextEncoding { context, source }
    })
}

/// Serializes TXI data to bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(txi)))]
pub fn write_txi_to_vec(txi: &Txi) -> Result<Vec<u8>, TxiError> {
    write_txi_to_vec_with_options(txi, TxiWriteOptions::default())
}

/// Serializes TXI data to bytes with explicit serialization options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(txi, options))
)]
pub fn write_txi_to_vec_with_options(
    txi: &Txi,
    options: TxiWriteOptions,
) -> Result<Vec<u8>, TxiError> {
    let mut cursor = Cursor::new(Vec::new());
    write_txi_with_options(&mut cursor, txi, options)?;
    Ok(cursor.into_inner())
}

fn split_command_arguments(line: &str) -> (&str, &str) {
    if let Some((command, arguments)) = line.split_once(char::is_whitespace) {
        (command.trim(), arguments.trim())
    } else {
        (line.trim(), "")
    }
}

fn policy_normalize_command(command: &str) -> String {
    command.trim().to_ascii_lowercase()
}

fn is_coordinate_block_command(command: &str) -> bool {
    let command = policy_normalize_command(command);
    command == UPPER_LEFT_COORDS_COMMAND || command == LOWER_RIGHT_COORDS_COMMAND
}

fn normalize_command(raw_command: &str, normalized_command: &str, mode: TxiCommandMode) -> String {
    match mode {
        TxiCommandMode::PolicyNormalized => normalized_command.to_string(),
        TxiCommandMode::SourcePreserving => raw_command.trim().to_string(),
    }
}

fn normalize_output_command(command: &str, mode: TxiCommandMode) -> String {
    match mode {
        TxiCommandMode::PolicyNormalized => policy_normalize_command(command),
        TxiCommandMode::SourcePreserving => command.trim().to_string(),
    }
}

fn is_known_command(command: &str) -> bool {
    let command = policy_normalize_command(command);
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

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_MENU_FONT_TXI: &[u8] =
        include_bytes!("../../../fixtures/textures/lbl_menudarr.txi");
    const PYKOTOR_CUBE_TXI: &[u8] = include_bytes!("../../../fixtures/textures/cube/cm_506ond.txi");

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
        let txi = read_txi_from_bytes_with_options(
            b"decal1",
            TxiReadOptions {
                compatibility_decal1_alias: true,
                ..TxiReadOptions::default()
            },
        )
        .expect("must parse");
        assert_eq!(txi.entries.len(), 1);
        assert!(matches!(
            &txi.entries[0],
            TxiEntry::Directive(TxiDirective { command, arguments }) if command == "decal" && arguments == "1"
        ));
    }

    #[test]
    fn default_mode_preserves_decal1_token() {
        let txi = read_txi_from_bytes(b"decal1").expect("must parse");
        assert_eq!(txi.entries.len(), 1);
        assert!(matches!(
            &txi.entries[0],
            TxiEntry::Directive(TxiDirective { command, arguments }) if command == "decal1" && arguments.is_empty()
        ));
    }

    #[test]
    fn source_preserving_mode_keeps_command_spelling() {
        let txi = read_txi_from_bytes_with_options(
            b"DeCaL1",
            TxiReadOptions {
                command_mode: TxiCommandMode::SourcePreserving,
                ..TxiReadOptions::default()
            },
        )
        .expect("must parse");
        assert_eq!(txi.entries.len(), 1);
        assert!(matches!(
            &txi.entries[0],
            TxiEntry::Directive(TxiDirective { command, arguments }) if command == "DeCaL1" && arguments.is_empty()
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
    fn source_preserving_writer_keeps_command_tokens() {
        let txi = Txi {
            entries: vec![
                TxiEntry::Directive(TxiDirective {
                    command: "DeCaL1".to_string(),
                    arguments: String::new(),
                }),
                TxiEntry::CoordinateBlock(TxiCoordinateBlock {
                    command: "UpperLeftCoords".to_string(),
                    declared_count: 1,
                    coordinates: vec![TxiCoordinate {
                        u: 0.0,
                        v: 0.0,
                        w: 0,
                    }],
                }),
            ],
        };

        let source_bytes = write_txi_to_vec_with_options(
            &txi,
            TxiWriteOptions {
                command_mode: TxiCommandMode::SourcePreserving,
            },
        )
        .expect("source-preserving write should succeed");
        let normalized_bytes = write_txi_to_vec(&txi).expect("policy-default write should succeed");

        assert!(String::from_utf8_lossy(&source_bytes).starts_with("DeCaL1\nUpperLeftCoords 1\n"));
        assert!(
            String::from_utf8_lossy(&normalized_bytes).starts_with("decal1\nupperleftcoords 1\n")
        );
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
    fn unknown_command_is_preserved_verbatim() {
        // The engine silently ignores unknown commands (Ghidra: `CAurTextureBasic::ParseField`
        // `0x00422390` — no match → silent return). Our parser stores them as `TxiDirective`
        // and the writer re-emits them unchanged for fidelity. A `trace_warn!` is emitted when
        // the `tracing` feature is enabled, but that does not affect parsing or roundtrip.
        let bytes = b"mipmap 0\nunknown_cmd foo bar\n";
        let txi = read_txi_from_bytes(bytes).expect("must parse");
        assert_eq!(txi.entries.len(), 2);
        assert!(matches!(
            &txi.entries[1],
            TxiEntry::Directive(TxiDirective { command, arguments })
                if command == "unknown_cmd" && arguments == "foo bar"
        ));
        let out = write_txi_to_vec(&txi).expect("must write");
        assert_eq!(out, bytes);
    }

    #[test]
    fn rejects_malformed_coordinate_count() {
        let err = read_txi_from_bytes(b"upperleftcoords nope\n").expect_err("must fail");
        assert!(matches!(err, TxiError::InvalidData(_)));
    }
}
