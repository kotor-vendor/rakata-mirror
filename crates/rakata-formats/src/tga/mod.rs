//! TGA (Targa) reader and writer.
//!
//! This module provides a Rust-centric TGA API for KotOR texture workflows:
//! - parse many TGA source variants into a normalized top-left RGBA8 buffer,
//! - write lossless-passthrough or canonical output.
//!
//! Parsing is backed by `tinytga` for robust header/color-map/RLE handling.
//!
//! ## KotOR Notes
//! - Reader defaults target canonical vanilla KotOR (K1) image types
//!   (`1`, `2`, `3`, `9`, `10`) and reject non-canonical variants such as
//!   grayscale RLE (`type 11`) unless compatibility mode is explicitly enabled.
//! - Writer default: lossless passthrough when pixels are unmodified (the 18-byte
//!   header and raw image sections are re-emitted verbatim). For new files or
//!   edited pixels, output is canonical uncompressed true-color (type `2`, 32-bit,
//!   top-left origin). K1 ignores `image_type` and `image_descriptor` entirely
//!   (confirmed Ghidra evidence -- see `docs/notes/texture_formats.md`).
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (18 bytes)            |
//! +------------------------------+
//! | Image ID (id_len bytes)      |
//! +------------------------------+
//! | Optional color map           |
//! +------------------------------+
//! | Pixel data                   |
//! +------------------------------+
//! | Optional footer/extensions   |
//! +------------------------------+
//! ```

mod reader;
mod writer;

pub use reader::{
    read_tga, read_tga_from_bytes, read_tga_from_bytes_with_options, read_tga_with_options,
};
pub use writer::{write_tga, write_tga_to_vec};

use thiserror::Error;
use tinytga::{Bpp, ParseError};

use crate::binary::{DecodeBinary, EncodeBinary};

/// Parsed TGA data category from the source header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TgaDataType {
    /// No image data.
    NoData,
    /// Color-mapped image data.
    ColorMapped,
    /// True-color image data.
    TrueColor,
    /// Black-and-white (grayscale) image data.
    BlackAndWhite,
}

/// Source TGA compression mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TgaCompression {
    /// Uncompressed image data.
    Uncompressed,
    /// Run-length encoded image data.
    Rle,
}

/// Source TGA image origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TgaOrigin {
    /// Origin at bottom-left.
    BottomLeft,
    /// Origin at bottom-right.
    BottomRight,
    /// Origin at top-left.
    TopLeft,
    /// Origin at top-right.
    TopRight,
}

/// Source TGA bit depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TgaBitsPerPixel {
    /// 8 bits per pixel.
    Bits8,
    /// 16 bits per pixel.
    Bits16,
    /// 24 bits per pixel.
    Bits24,
    /// 32 bits per pixel.
    Bits32,
}

impl TgaBitsPerPixel {
    pub(super) fn try_from_tinytga(value: Bpp) -> Result<Self, TgaBinaryError> {
        match value {
            Bpp::Bits8 => Ok(Self::Bits8),
            Bpp::Bits16 => Ok(Self::Bits16),
            Bpp::Bits24 => Ok(Self::Bits24),
            Bpp::Bits32 => Ok(Self::Bits32),
            _ => Err(TgaBinaryError::InvalidHeader(
                "unsupported bits-per-pixel value in source header".into(),
            )),
        }
    }

    /// Returns the numeric bit depth.
    pub fn bits(self) -> u8 {
        match self {
            Self::Bits8 => 8,
            Self::Bits16 => 16,
            Self::Bits24 => 24,
            Self::Bits32 => 32,
        }
    }
}

/// Source TGA header metadata captured during parsing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TgaHeader {
    /// Image ID length field.
    pub id_len: u8,
    /// Whether the source declared a color map.
    pub has_color_map: bool,
    /// Source data type.
    pub data_type: TgaDataType,
    /// Source compression mode.
    pub compression: TgaCompression,
    /// Source color-map start index.
    pub color_map_start: u16,
    /// Source color-map entry count.
    pub color_map_len: u16,
    /// Source color-map entry depth.
    pub color_map_depth: Option<TgaBitsPerPixel>,
    /// Source X origin.
    pub x_origin: u16,
    /// Source Y origin.
    pub y_origin: u16,
    /// Image width in pixels.
    pub width: u16,
    /// Image height in pixels.
    pub height: u16,
    /// Source pixel depth for image data entries.
    pub pixel_depth: TgaBitsPerPixel,
    /// Source origin interpretation.
    pub image_origin: TgaOrigin,
    /// Source alpha channel depth field.
    pub alpha_channel_depth: u8,
}

/// Raw source sections captured from parsed TGA bytes.
///
/// These fields enable lossless passthrough: when pixel content has not been
/// edited since parse time (detected via `rgba_snapshot`), the writer re-emits
/// the raw source sections verbatim, producing byte-identical output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TgaSourceSections {
    /// Raw 18-byte TGA header captured verbatim from the source file.
    pub raw_header: [u8; 18],
    /// Raw color-map payload bytes from the source file.
    pub color_map_bytes: Vec<u8>,
    /// Raw encoded source image-data bytes.
    pub image_data_bytes: Vec<u8>,
    /// Raw trailing bytes after image data (extension/developer/footer blocks).
    pub trailer_bytes: Vec<u8>,
    /// Normalized RGBA snapshot captured at parse time.
    ///
    /// Used to detect whether pixel content was edited after parsing.
    /// If `rgba_snapshot == tga.rgba_pixels` at write time, the raw sections
    /// are re-emitted verbatim (lossless passthrough).
    pub rgba_snapshot: Vec<u8>,
}

/// In-memory TGA image.
///
/// Pixel data is always normalized to top-left RGBA8888 row-major order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tga {
    /// Source header metadata.
    pub header: TgaHeader,
    /// Source image ID bytes.
    pub image_id: Vec<u8>,
    /// Normalized RGBA8888 pixel buffer.
    pub rgba_pixels: Vec<u8>,
    /// Optional raw source sections retained from parse-time bytes.
    pub source_sections: Option<TgaSourceSections>,
}

impl Tga {
    /// Creates a canonical RGBA image.
    pub fn new_rgba(width: u16, height: u16, rgba_pixels: Vec<u8>) -> Result<Self, TgaBinaryError> {
        validate_rgba_len(width, height, &rgba_pixels)?;

        Ok(Self {
            header: TgaHeader {
                id_len: 0,
                has_color_map: false,
                data_type: TgaDataType::TrueColor,
                compression: TgaCompression::Uncompressed,
                color_map_start: 0,
                color_map_len: 0,
                color_map_depth: None,
                x_origin: 0,
                y_origin: 0,
                width,
                height,
                pixel_depth: TgaBitsPerPixel::Bits32,
                image_origin: TgaOrigin::TopLeft,
                alpha_channel_depth: 8,
            },
            image_id: Vec::new(),
            rgba_pixels,
            source_sections: None,
        })
    }
}

impl DecodeBinary for Tga {
    type Error = TgaBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_tga_from_bytes(bytes)
    }
}

impl EncodeBinary for Tga {
    type Error = TgaBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_tga_to_vec(self)
    }
}

/// Errors produced while parsing or serializing TGA data.
#[derive(Debug, Error)]
pub enum TgaBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// TGA parser-level error from `tinytga`.
    #[error("TGA parse error: {0:?}")]
    Parse(ParseError),
    /// Invalid or unsupported source header/data relationship.
    #[error("invalid TGA header: {0}")]
    InvalidHeader(String),
    /// Invalid image data body.
    #[error("invalid TGA data: {0}")]
    InvalidData(String),
    /// Value cannot fit target integer width.
    #[error("value overflow while handling field `{0}`")]
    ValueOverflow(&'static str),
}

impl From<ParseError> for TgaBinaryError {
    fn from(value: ParseError) -> Self {
        Self::Parse(value)
    }
}

/// TGA reader option set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TgaReadOptions {
    /// Input policy for accepted source variants.
    pub input: TgaReadMode,
}

impl Default for TgaReadOptions {
    fn default() -> Self {
        Self {
            input: TgaReadMode::CanonicalK1,
        }
    }
}

/// TGA reader input policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TgaReadMode {
    /// Accept only vanilla-safe K1 source variants.
    ///
    /// This mode admits image types `1`, `2`, `3`, `9`, and `10` and keeps
    /// true-color RLE constrained to 24/32-bit payloads.
    CanonicalK1,
    /// Accept broader TGA variants for tooling compatibility.
    Compatibility,
}

pub(super) fn checked_pixel_count(width: usize, height: usize) -> Result<usize, TgaBinaryError> {
    width
        .checked_mul(height)
        .ok_or(TgaBinaryError::ValueOverflow("pixel count"))
}

pub(super) fn validate_rgba_len(
    width: u16,
    height: u16,
    rgba: &[u8],
) -> Result<(), TgaBinaryError> {
    let pixel_count = checked_pixel_count(usize::from(width), usize::from(height))?;
    let expected_len = pixel_count
        .checked_mul(4)
        .ok_or(TgaBinaryError::ValueOverflow("rgba length"))?;

    if expected_len != rgba.len() {
        return Err(TgaBinaryError::InvalidData(format!(
            "RGBA length mismatch: expected {expected_len}, got {}",
            rgba.len()
        )));
    }

    Ok(())
}
