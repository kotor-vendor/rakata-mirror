//! TXI ASCII writer.

use std::io::{Cursor, Write};

use crate::binary;

use super::{apply_command_mode, Txi, TxiEntry, TxiError, TxiWriteOptions};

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
                let command = apply_command_mode(&directive.command, options.command_mode);
                if directive.arguments.is_empty() {
                    lines.push(command);
                } else {
                    lines.push(format!("{command} {}", directive.arguments));
                }
            }
            TxiEntry::CoordinateBlock(block) => {
                let command = apply_command_mode(&block.command, options.command_mode);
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
