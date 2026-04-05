//! TXI ASCII reader.

use std::io::Read;

use rakata_core::{decode_text_strict, TextEncoding};

use super::{
    Txi, TxiCommandMode, TxiCoordinate, TxiCoordinateBlock, TxiDirective, TxiEntry, TxiError,
    TxiReadOptions, DECAL1_ALIAS, DECAL_COMMAND, LOWER_RIGHT_COORDS_COMMAND,
    UPPER_LEFT_COORDS_COMMAND,
};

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
        let mut lowered = raw_command.to_ascii_lowercase();
        let mut arguments = raw_args.to_string();
        if options.compatibility_decal1_alias
            && matches!(options.command_mode, TxiCommandMode::PolicyNormalized)
            && lowered == DECAL1_ALIAS
        {
            lowered = DECAL_COMMAND.to_string();
            if arguments.is_empty() {
                arguments = "1".into();
            }
        }
        let command = match options.command_mode {
            TxiCommandMode::PolicyNormalized => lowered.clone(),
            TxiCommandMode::SourcePreserving => raw_command.to_string(),
        };

        if is_coordinate_block_command(&lowered) {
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
                if is_known_command(&candidate_command.to_ascii_lowercase()) {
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

        if !is_known_command(&lowered) {
            crate::trace_warn!(
                command = lowered.as_str(),
                line = line_index + 1,
                "TXI: unrecognized command `{lowered}` (line {}); storing verbatim",
                line_index + 1
            );
        }
        entries.push(TxiEntry::Directive(TxiDirective { command, arguments }));
        line_index += 1;
    }

    Ok(Txi { entries })
}

fn split_command_arguments(line: &str) -> (&str, &str) {
    if let Some((command, arguments)) = line.split_once(char::is_whitespace) {
        (command.trim(), arguments.trim())
    } else {
        (line.trim(), "")
    }
}

/// Checks whether a lowercase command token is a coordinate block command.
fn is_coordinate_block_command(lowered: &str) -> bool {
    lowered == UPPER_LEFT_COORDS_COMMAND || lowered == LOWER_RIGHT_COORDS_COMMAND
}

/// Checks whether a lowercase command token is a recognized TXI command.
fn is_known_command(lowered: &str) -> bool {
    matches!(
        lowered,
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
    use crate::txi::{write_txi_to_vec, write_txi_to_vec_with_options, TxiWriteOptions};

    const MENU_FONT_TXI: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/textures/lbl_menudarr.txi"
    ));
    const CUBE_TXI: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/textures/cube/cm_506ond.txi"
    ));

    #[test]
    fn parses_menu_font_txi_fixture() {
        let txi = read_txi_from_bytes(MENU_FONT_TXI).expect("fixture should parse");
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
        let parsed = read_txi_from_bytes(CUBE_TXI).expect("fixture should parse");
        let bytes = write_txi_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_txi_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn writer_rejects_unencodable_text() {
        let mut txi = Txi::new();
        txi.push_directive("controllerscript", "emoji_\u{1f600}");
        let err = write_txi_to_vec(&txi).expect_err("must fail");
        assert!(matches!(err, TxiError::TextEncoding { .. }));
    }

    #[test]
    fn unknown_command_is_preserved_verbatim() {
        // The engine silently ignores unknown commands (Ghidra: `CAurTextureBasic::ParseField`
        // `0x00422390` -- no match -> silent return). Our parser stores them as `TxiDirective`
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
