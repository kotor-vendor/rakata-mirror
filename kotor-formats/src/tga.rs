//! TGA (Targa) reader and writer.
//!
//! This module provides a Rust-centric TGA API for KotOR texture workflows:
//! - parse many TGA source variants into a normalized top-left RGBA8 buffer,
//! - write canonical output or a source-preserving mode.
//!
//! Parsing is backed by `tinytga` for robust header/color-map/RLE handling.
//!
//! ## KotOR Notes
//! - Reader defaults target canonical vanilla KotOR (K1) image types
//!   (`1`, `2`, `3`, `9`, `10`) and reject non-canonical variants such as
//!   grayscale RLE (`type 11`) unless compatibility mode is explicitly enabled.
//! - Canonical writer output is always vanilla-safe uncompressed true-color
//!   (type `2`, 32-bit, top-left origin).
//! - Source-preserving mode is non-canonical by design, but still enforces
//!   vanilla guardrails where known (for example, rejecting grayscale RLE
//!   `type 11` emission). This mode is available only with the
//!   `tga-source-preserving` crate feature.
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

use std::io::{Cursor, Read, Write};
#[cfg(feature = "tga-source-preserving")]
use std::collections::HashMap;
use thiserror::Error;

use tinytga::{Bpp, Compression, DataType, ImageOrigin, ParseError, RawTga};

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
    fn try_from_tinytga(value: Bpp) -> Result<Self, TgaBinaryError> {
        match value {
            Bpp::Bits8 => Ok(Self::Bits8),
            Bpp::Bits16 => Ok(Self::Bits16),
            Bpp::Bits24 => Ok(Self::Bits24),
            Bpp::Bits32 => Ok(Self::Bits32),
            _ => Err(TgaBinaryError::InvalidHeader(
                "unsupported bits-per-pixel value in source header".to_string(),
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
/// These fields allow source-preserving writes to re-emit non-canonical payload
/// segments that are not reconstructible from normalized RGBA alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TgaSourceSections {
    /// Raw color-map payload bytes from the source file.
    pub color_map_bytes: Vec<u8>,
    /// Raw encoded source image-data bytes.
    pub image_data_bytes: Vec<u8>,
    /// Raw trailing bytes after image data (extension/developer/footer blocks).
    pub trailer_bytes: Vec<u8>,
    /// Normalized RGBA snapshot captured at parse time.
    ///
    /// Source-preserving passthrough paths can use this to detect whether pixel
    /// content was edited after parsing.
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

/// TGA writer option set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TgaWriteOptions {
    /// Output policy for the serialized TGA stream.
    pub output: TgaWriteMode,
}

impl Default for TgaWriteOptions {
    fn default() -> Self {
        Self {
            output: TgaWriteMode::Canonical,
        }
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

/// TGA writer output policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TgaWriteMode {
    /// Emit canonical uncompressed 32-bit top-left output.
    Canonical,
    /// Emit non-canonical output that preserves source header orientation and
    /// source compression policy (`uncompressed` or `RLE`) where possible.
    ///
    /// This mode preserves `x_origin`, `y_origin`, `image_origin`, and source
    /// compression mode. For non-true-color payloads, unchanged parsed payloads
    /// are passed through verbatim; edited payloads are re-encoded while
    /// preserving source header fields. Color-mapped edits are constrained to
    /// colors representable by the original palette.
    /// If parse-time source sections are available, color-map and trailer bytes
    /// are also re-emitted.
    #[cfg(feature = "tga-source-preserving")]
    SourcePreserving,
}

/// Reads TGA data from a reader.
pub fn read_tga<R: Read>(reader: &mut R) -> Result<Tga, TgaBinaryError> {
    read_tga_with_options(reader, TgaReadOptions::default())
}

/// Reads TGA data from a reader with explicit options.
pub fn read_tga_with_options<R: Read>(
    reader: &mut R,
    options: TgaReadOptions,
) -> Result<Tga, TgaBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_tga_from_bytes_with_options(&bytes, options)
}

/// Reads TGA data from bytes.
pub fn read_tga_from_bytes(bytes: &[u8]) -> Result<Tga, TgaBinaryError> {
    read_tga_from_bytes_with_options(bytes, TgaReadOptions::default())
}

/// Reads TGA data from bytes with explicit options.
pub fn read_tga_from_bytes_with_options(
    bytes: &[u8],
    options: TgaReadOptions,
) -> Result<Tga, TgaBinaryError> {
    let raw = RawTga::from_slice(bytes)?;
    let source_header = raw.header();

    if source_header.width == 0 || source_header.height == 0 {
        return Err(TgaBinaryError::InvalidHeader(
            "width/height must be non-zero".to_string(),
        ));
    }

    if matches!(source_header.data_type, DataType::NoData) {
        return Err(TgaBinaryError::InvalidHeader(
            "image declares no pixel data".to_string(),
        ));
    }

    validate_read_header_mode(&source_header, options.input)?;
    validate_uncompressed_source_size(&raw)?;

    let width = usize::from(source_header.width);
    let height = usize::from(source_header.height);
    let pixel_count = checked_pixel_count(width, height)?;
    let mut rgba = vec![0_u8; pixel_count * 4];

    for raw_pixel in raw.pixels() {
        let mut x = usize::try_from(raw_pixel.position.x).map_err(|_| {
            TgaBinaryError::InvalidData("pixel x position out of range".to_string())
        })?;
        let y = usize::try_from(raw_pixel.position.y).map_err(|_| {
            TgaBinaryError::InvalidData("pixel y position out of range".to_string())
        })?;

        if x >= width || y >= height {
            return Err(TgaBinaryError::InvalidData(
                "pixel position outside declared bounds".to_string(),
            ));
        }

        if matches!(
            source_header.image_origin,
            ImageOrigin::TopRight | ImageOrigin::BottomRight
        ) {
            x = width - 1 - x;
        }

        let source_color = resolve_raw_pixel_color(&raw, &source_header, raw_pixel.color)?;
        let rgba_pixel = decode_raw_color(
            source_color,
            raw.color_bpp(),
            source_header.alpha_channel_depth,
        )?;

        let offset = (y * width + x)
            .checked_mul(4)
            .ok_or(TgaBinaryError::ValueOverflow("rgba offset"))?;
        rgba[offset..offset + 4].copy_from_slice(&rgba_pixel);
    }

    let source_sections = extract_source_sections(bytes, &source_header, &raw, &rgba)?;
    let header = map_header(source_header)?;
    let image_id = raw.image_id().unwrap_or(&[]).to_vec();

    Ok(Tga {
        header,
        image_id,
        rgba_pixels: rgba,
        source_sections: Some(source_sections),
    })
}

fn validate_read_header_mode(
    header: &tinytga::TgaHeader,
    mode: TgaReadMode,
) -> Result<(), TgaBinaryError> {
    if matches!(mode, TgaReadMode::Compatibility) {
        return Ok(());
    }

    let supported_type = matches!(
        (header.data_type, header.compression),
        (DataType::ColorMapped, Compression::Uncompressed)
            | (DataType::ColorMapped, Compression::Rle)
            | (DataType::TrueColor, Compression::Uncompressed)
            | (DataType::TrueColor, Compression::Rle)
            | (DataType::BlackAndWhite, Compression::Uncompressed)
    );
    if !supported_type {
        return Err(TgaBinaryError::InvalidHeader(
            "canonical K1 reader rejects unsupported TGA image type".to_string(),
        ));
    }

    if !matches!(header.pixel_depth, Bpp::Bits8 | Bpp::Bits24 | Bpp::Bits32) {
        return Err(TgaBinaryError::InvalidHeader(
            "canonical K1 reader only supports 8/24/32-bit source pixel depth".to_string(),
        ));
    }

    if matches!(
        (header.data_type, header.compression),
        (DataType::TrueColor, Compression::Rle)
    ) && !matches!(header.pixel_depth, Bpp::Bits24 | Bpp::Bits32)
    {
        return Err(TgaBinaryError::InvalidHeader(
            "canonical K1 reader requires true-color RLE payloads to be 24 or 32-bit"
                .to_string(),
        ));
    }

    Ok(())
}

/// Writes TGA data to a writer.
///
/// Output is canonicalized to uncompressed true-color 32-bit BGRA with
/// top-left origin and 8-bit alpha.
pub fn write_tga<W: Write>(writer: &mut W, tga: &Tga) -> Result<(), TgaBinaryError> {
    write_tga_with_options(writer, tga, TgaWriteOptions::default())
}

/// Writes TGA data to a writer with explicit options.
pub fn write_tga_with_options<W: Write>(
    writer: &mut W,
    tga: &Tga,
    options: TgaWriteOptions,
) -> Result<(), TgaBinaryError> {
    validate_rgba_len(tga.header.width, tga.header.height, &tga.rgba_pixels)?;

    match options.output {
        TgaWriteMode::Canonical => write_tga_canonical(writer, tga),
        #[cfg(feature = "tga-source-preserving")]
        TgaWriteMode::SourcePreserving => write_tga_source_preserving(writer, tga),
    }
}

/// Serializes TGA data into a byte vector.
pub fn write_tga_to_vec(tga: &Tga) -> Result<Vec<u8>, TgaBinaryError> {
    write_tga_to_vec_with_options(tga, TgaWriteOptions::default())
}

/// Serializes TGA data into a byte vector with explicit options.
pub fn write_tga_to_vec_with_options(
    tga: &Tga,
    options: TgaWriteOptions,
) -> Result<Vec<u8>, TgaBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_tga_with_options(&mut cursor, tga, options)?;
    Ok(cursor.into_inner())
}

fn map_header(source: tinytga::TgaHeader) -> Result<TgaHeader, TgaBinaryError> {
    Ok(TgaHeader {
        id_len: source.id_len,
        has_color_map: source.has_color_map,
        data_type: map_data_type(source.data_type),
        compression: map_compression(source.compression),
        color_map_start: source.color_map_start,
        color_map_len: source.color_map_len,
        color_map_depth: source
            .color_map_depth
            .map(TgaBitsPerPixel::try_from_tinytga)
            .transpose()?,
        x_origin: source.x_origin,
        y_origin: source.y_origin,
        width: source.width,
        height: source.height,
        pixel_depth: TgaBitsPerPixel::try_from_tinytga(source.pixel_depth)?,
        image_origin: map_origin(source.image_origin),
        alpha_channel_depth: source.alpha_channel_depth,
    })
}

fn map_data_type(data_type: DataType) -> TgaDataType {
    match data_type {
        DataType::NoData => TgaDataType::NoData,
        DataType::ColorMapped => TgaDataType::ColorMapped,
        DataType::TrueColor => TgaDataType::TrueColor,
        DataType::BlackAndWhite => TgaDataType::BlackAndWhite,
    }
}

fn map_compression(compression: Compression) -> TgaCompression {
    match compression {
        Compression::Uncompressed => TgaCompression::Uncompressed,
        Compression::Rle => TgaCompression::Rle,
    }
}

fn map_origin(origin: ImageOrigin) -> TgaOrigin {
    match origin {
        ImageOrigin::BottomLeft => TgaOrigin::BottomLeft,
        ImageOrigin::BottomRight => TgaOrigin::BottomRight,
        ImageOrigin::TopLeft => TgaOrigin::TopLeft,
        ImageOrigin::TopRight => TgaOrigin::TopRight,
    }
}

fn source_color_map_len_from_tinytga(header: &tinytga::TgaHeader) -> Result<usize, TgaBinaryError> {
    if !header.has_color_map {
        return Ok(0);
    }
    let depth = header.color_map_depth.ok_or_else(|| {
        TgaBinaryError::InvalidHeader(
            "source header declares color map but omits color-map depth".to_string(),
        )
    })?;
    usize::from(header.color_map_len)
        .checked_mul(usize::from(depth.bytes()))
        .ok_or(TgaBinaryError::ValueOverflow("color map byte length"))
}

#[cfg(feature = "tga-source-preserving")]
fn source_color_map_len(header: &TgaHeader) -> Result<usize, TgaBinaryError> {
    if !header.has_color_map {
        return Ok(0);
    }
    let depth = header.color_map_depth.ok_or_else(|| {
        TgaBinaryError::InvalidHeader(
            "source-preserving write requires color_map_depth when color map is present"
                .to_string(),
        )
    })?;
    usize::from(header.color_map_len)
        .checked_mul(usize::from(depth.bits() / 8))
        .ok_or(TgaBinaryError::ValueOverflow("color map byte length"))
}

fn extract_source_sections(
    bytes: &[u8],
    source_header: &tinytga::TgaHeader,
    raw: &RawTga<'_>,
    rgba: &[u8],
) -> Result<TgaSourceSections, TgaBinaryError> {
    const TGA_HEADER_LEN: usize = 18;
    let id_end = TGA_HEADER_LEN
        .checked_add(usize::from(source_header.id_len))
        .ok_or(TgaBinaryError::ValueOverflow("image id end offset"))?;
    let color_map_len = source_color_map_len_from_tinytga(source_header)?;
    let color_map_end = id_end
        .checked_add(color_map_len)
        .ok_or(TgaBinaryError::ValueOverflow("color map end offset"))?;
    let image_data_end = color_map_end
        .checked_add(raw.image_data().len())
        .ok_or(TgaBinaryError::ValueOverflow("image data end offset"))?;

    if image_data_end > bytes.len() || color_map_end > bytes.len() || id_end > bytes.len() {
        return Err(TgaBinaryError::InvalidData(
            "source layout offsets exceed source byte length".to_string(),
        ));
    }

    Ok(TgaSourceSections {
        color_map_bytes: bytes[id_end..color_map_end].to_vec(),
        image_data_bytes: bytes[color_map_end..image_data_end].to_vec(),
        trailer_bytes: bytes[image_data_end..].to_vec(),
        rgba_snapshot: rgba.to_vec(),
    })
}

fn write_tga_canonical<W: Write>(writer: &mut W, tga: &Tga) -> Result<(), TgaBinaryError> {
    let id_len = u8::try_from(tga.image_id.len()).map_err(|_| {
        TgaBinaryError::InvalidHeader("image_id is longer than 255 bytes".to_string())
    })?;

    writer.write_all(&[id_len])?;
    writer.write_all(&[0])?; // no color map
    writer.write_all(&[2])?; // uncompressed true-color

    writer.write_all(&0_u16.to_le_bytes())?; // color_map_start
    writer.write_all(&0_u16.to_le_bytes())?; // color_map_len
    writer.write_all(&[0])?; // color_map_depth

    writer.write_all(&0_u16.to_le_bytes())?; // x_origin
    writer.write_all(&0_u16.to_le_bytes())?; // y_origin
    writer.write_all(&tga.header.width.to_le_bytes())?;
    writer.write_all(&tga.header.height.to_le_bytes())?;
    writer.write_all(&[32])?; // pixel depth
    writer.write_all(&[0x20 | 0x08])?; // top-left origin + 8-bit alpha
    writer.write_all(&tga.image_id)?;
    write_truecolor_uncompressed(writer, &tga.rgba_pixels, true)?;
    Ok(())
}

#[cfg(feature = "tga-source-preserving")]
fn write_tga_source_preserving<W: Write>(writer: &mut W, tga: &Tga) -> Result<(), TgaBinaryError> {
    let id_len = u8::try_from(tga.image_id.len()).map_err(|_| {
        TgaBinaryError::InvalidHeader("image_id is longer than 255 bytes".to_string())
    })?;

    let color_map_len = source_color_map_len(&tga.header)?;
    let color_map_type = if tga.header.has_color_map { 1_u8 } else { 0_u8 };
    let color_map_depth = if tga.header.has_color_map {
        tga.header
            .color_map_depth
            .ok_or_else(|| {
                TgaBinaryError::InvalidHeader(
                    "source-preserving write requires color_map_depth when color map is present"
                        .to_string(),
                )
            })?
            .bits()
    } else {
        0
    };
    let source_sections = tga.source_sections.as_ref();
    let color_map_bytes = if tga.header.has_color_map {
        let source = source_sections.ok_or_else(|| {
            TgaBinaryError::InvalidHeader(
                "source-preserving color-map write requires parsed source sections".to_string(),
            )
        })?;
        if source.color_map_bytes.len() != color_map_len {
            return Err(TgaBinaryError::InvalidData(format!(
                "source color-map length mismatch: expected {color_map_len}, got {}",
                source.color_map_bytes.len()
            )));
        }
        source.color_map_bytes.as_slice()
    } else {
        &[]
    };

    let image_type = source_preserving_image_type(&tga.header)?;
    let use_rle = matches!(tga.header.compression, TgaCompression::Rle);
    let is_true_color = matches!(tga.header.data_type, TgaDataType::TrueColor);
    let (pixel_depth, alpha_depth, include_alpha) = if is_true_color {
        let (depth, alpha, include_alpha) = source_preserving_pixel_format(&tga.header);
        (depth, alpha, include_alpha)
    } else {
        (
            tga.header.pixel_depth.bits(),
            tga.header.alpha_channel_depth.min(8),
            false,
        )
    };
    let image_descriptor =
        (alpha_depth & 0x0F) | origin_to_descriptor_bits(tga.header.image_origin);

    writer.write_all(&[id_len])?;
    writer.write_all(&[color_map_type])?;
    writer.write_all(&[image_type])?;
    writer.write_all(&tga.header.color_map_start.to_le_bytes())?;
    writer.write_all(&tga.header.color_map_len.to_le_bytes())?;
    writer.write_all(&[color_map_depth])?;
    writer.write_all(&tga.header.x_origin.to_le_bytes())?;
    writer.write_all(&tga.header.y_origin.to_le_bytes())?;
    writer.write_all(&tga.header.width.to_le_bytes())?;
    writer.write_all(&tga.header.height.to_le_bytes())?;
    writer.write_all(&[pixel_depth])?;
    writer.write_all(&[image_descriptor])?;
    writer.write_all(&tga.image_id)?;
    writer.write_all(color_map_bytes)?;

    let width = usize::from(tga.header.width);
    let height = usize::from(tga.header.height);
    let oriented = oriented_rgba_pixels(&tga.rgba_pixels, width, height, tga.header.image_origin)?;

    if is_true_color {
        if use_rle {
            write_truecolor_rle(writer, &oriented, include_alpha)?;
        } else {
            write_truecolor_uncompressed(writer, &oriented, include_alpha)?;
        }
    } else {
        if let Some(source) = source_sections {
            if source.rgba_snapshot == tga.rgba_pixels {
                writer.write_all(&source.image_data_bytes)?;
            } else {
                let encoded = encode_non_true_color_image_data(tga, source, &oriented)?;
                write_non_true_color_payload(writer, &encoded, use_rle, tga.header.pixel_depth)?;
            }
        } else {
            return Err(TgaBinaryError::InvalidHeader(
                "source-preserving non-true-color write requires parsed source sections"
                    .to_string(),
            ));
        }
    }

    if let Some(source) = source_sections {
        writer.write_all(&source.trailer_bytes)?;
    }

    Ok(())
}

#[cfg(feature = "tga-source-preserving")]
fn source_preserving_image_type(header: &TgaHeader) -> Result<u8, TgaBinaryError> {
    if matches!(header.data_type, TgaDataType::BlackAndWhite)
        && matches!(header.compression, TgaCompression::Rle)
    {
        return Err(TgaBinaryError::InvalidHeader(
            "source-preserving grayscale RLE (type 11) is rejected for vanilla parity".to_string(),
        ));
    }

    let base = match header.data_type {
        TgaDataType::NoData => {
            return Err(TgaBinaryError::InvalidHeader(
                "source-preserving write does not support no-data image type".to_string(),
            ));
        }
        TgaDataType::ColorMapped => 1_u8,
        TgaDataType::TrueColor => 2_u8,
        TgaDataType::BlackAndWhite => 3_u8,
    };
    Ok(if matches!(header.compression, TgaCompression::Rle) {
        base | 0x08
    } else {
        base
    })
}

#[cfg(feature = "tga-source-preserving")]
fn source_preserving_pixel_format(header: &TgaHeader) -> (u8, u8, bool) {
    match header.pixel_depth {
        TgaBitsPerPixel::Bits24 => (24, 0, false),
        TgaBitsPerPixel::Bits32 => (32, header.alpha_channel_depth.min(8), true),
        TgaBitsPerPixel::Bits8 | TgaBitsPerPixel::Bits16 => {
            if header.alpha_channel_depth > 0 {
                (32, header.alpha_channel_depth.min(8), true)
            } else {
                (24, 0, false)
            }
        }
    }
}

#[cfg(feature = "tga-source-preserving")]
fn origin_to_descriptor_bits(origin: TgaOrigin) -> u8 {
    match origin {
        TgaOrigin::BottomLeft => 0x00,
        TgaOrigin::BottomRight => 0x10,
        TgaOrigin::TopLeft => 0x20,
        TgaOrigin::TopRight => 0x30,
    }
}

#[cfg(feature = "tga-source-preserving")]
fn oriented_rgba_pixels(
    rgba: &[u8],
    width: usize,
    height: usize,
    origin: TgaOrigin,
) -> Result<Vec<u8>, TgaBinaryError> {
    let total_len = checked_pixel_count(width, height)?
        .checked_mul(4)
        .ok_or(TgaBinaryError::ValueOverflow("oriented rgba length"))?;
    if rgba.len() != total_len {
        return Err(TgaBinaryError::InvalidData(format!(
            "RGBA length mismatch: expected {total_len}, got {}",
            rgba.len()
        )));
    }

    let (top_origin, left_origin) = match origin {
        TgaOrigin::BottomLeft => (false, true),
        TgaOrigin::BottomRight => (false, false),
        TgaOrigin::TopLeft => (true, true),
        TgaOrigin::TopRight => (true, false),
    };

    let mut out = Vec::with_capacity(rgba.len());
    for y_stored in 0..height {
        let y_norm = if top_origin {
            y_stored
        } else {
            height - 1 - y_stored
        };
        for x_stored in 0..width {
            let x_norm = if left_origin {
                x_stored
            } else {
                width - 1 - x_stored
            };
            let offset = (y_norm * width + x_norm)
                .checked_mul(4)
                .ok_or(TgaBinaryError::ValueOverflow("oriented rgba offset"))?;
            out.extend_from_slice(&rgba[offset..offset + 4]);
        }
    }
    Ok(out)
}

fn write_truecolor_uncompressed<W: Write>(
    writer: &mut W,
    rgba_pixels: &[u8],
    include_alpha: bool,
) -> Result<(), TgaBinaryError> {
    for rgba in rgba_pixels.chunks_exact(4) {
        if include_alpha {
            writer.write_all(&[rgba[2], rgba[1], rgba[0], rgba[3]])?;
        } else {
            writer.write_all(&[rgba[2], rgba[1], rgba[0]])?;
        }
    }
    Ok(())
}

#[cfg(feature = "tga-source-preserving")]
fn write_truecolor_rle<W: Write>(
    writer: &mut W,
    rgba_pixels: &[u8],
    include_alpha: bool,
) -> Result<(), TgaBinaryError> {
    let stride = if include_alpha { 4 } else { 3 };
    let pixel_count = rgba_pixels
        .len()
        .checked_div(4)
        .ok_or(TgaBinaryError::ValueOverflow("pixel_count"))?;

    let mut encoded = Vec::with_capacity(pixel_count * stride);
    for rgba in rgba_pixels.chunks_exact(4) {
        encoded.extend_from_slice(&[rgba[2], rgba[1], rgba[0]]);
        if include_alpha {
            encoded.push(rgba[3]);
        }
    }

    write_rle_pixels(writer, &encoded, stride)
}

#[cfg(feature = "tga-source-preserving")]
fn write_non_true_color_payload<W: Write>(
    writer: &mut W,
    encoded_pixels: &[u8],
    use_rle: bool,
    pixel_depth: TgaBitsPerPixel,
) -> Result<(), TgaBinaryError> {
    let stride = usize::from(pixel_depth.bits() / 8);
    if stride == 0 {
        return Err(TgaBinaryError::InvalidHeader(
            "non-true-color write requires non-zero pixel depth".to_string(),
        ));
    }
    if encoded_pixels.len() % stride != 0 {
        return Err(TgaBinaryError::InvalidData(
            "non-true-color encoded payload length is not aligned to pixel depth".to_string(),
        ));
    }
    if use_rle {
        write_rle_pixels(writer, encoded_pixels, stride)
    } else {
        writer.write_all(encoded_pixels)?;
        Ok(())
    }
}

#[cfg(feature = "tga-source-preserving")]
fn write_rle_pixels<W: Write>(
    writer: &mut W,
    encoded_pixels: &[u8],
    stride: usize,
) -> Result<(), TgaBinaryError> {
    if stride == 0 || encoded_pixels.len() % stride != 0 {
        return Err(TgaBinaryError::InvalidData(
            "RLE payload length is not aligned to pixel stride".to_string(),
        ));
    }

    let pixel_count = encoded_pixels.len() / stride;
    let pixel = |index: usize| -> &[u8] {
        let start = index * stride;
        &encoded_pixels[start..start + stride]
    };

    let mut index = 0_usize;
    while index < pixel_count {
        let mut run_len = 1_usize;
        while index + run_len < pixel_count
            && run_len < 128
            && pixel(index + run_len) == pixel(index)
        {
            run_len += 1;
        }

        if run_len >= 2 {
            writer.write_all(&[(0x80 | ((run_len - 1) as u8))])?;
            writer.write_all(pixel(index))?;
            index += run_len;
            continue;
        }

        let raw_start = index;
        index += 1;
        while index < pixel_count {
            let mut lookahead_run = 1_usize;
            while index + lookahead_run < pixel_count
                && lookahead_run < 128
                && pixel(index + lookahead_run) == pixel(index)
            {
                lookahead_run += 1;
            }
            if lookahead_run >= 2 || index - raw_start >= 128 {
                break;
            }
            index += 1;
        }

        let raw_len = index - raw_start;
        writer.write_all(&[(raw_len - 1) as u8])?;
        let start = raw_start * stride;
        let end = index * stride;
        writer.write_all(&encoded_pixels[start..end])?;
    }

    Ok(())
}

#[cfg(feature = "tga-source-preserving")]
fn encode_non_true_color_image_data(
    tga: &Tga,
    source_sections: &TgaSourceSections,
    oriented_rgba: &[u8],
) -> Result<Vec<u8>, TgaBinaryError> {
    match tga.header.data_type {
        TgaDataType::ColorMapped => {
            encode_color_mapped_image_data(tga, source_sections, oriented_rgba)
        }
        TgaDataType::BlackAndWhite => encode_grayscale_image_data(tga, oriented_rgba),
        TgaDataType::NoData => Err(TgaBinaryError::InvalidHeader(
            "source-preserving write does not support no-data image type".to_string(),
        )),
        TgaDataType::TrueColor => Err(TgaBinaryError::InvalidHeader(
            "non-true-color encoder called for true-color payload".to_string(),
        )),
    }
}

#[cfg(feature = "tga-source-preserving")]
fn encode_color_mapped_image_data(
    tga: &Tga,
    source_sections: &TgaSourceSections,
    oriented_rgba: &[u8],
) -> Result<Vec<u8>, TgaBinaryError> {
    let palette = decode_color_map_rgba_palette(&tga.header, &source_sections.color_map_bytes)?;
    let mut lookup: HashMap<[u8; 4], u32> = HashMap::with_capacity(palette.len());
    let start = u32::from(tga.header.color_map_start);
    for (idx, rgba) in palette.iter().enumerate() {
        let raw_index = start
            .checked_add(
                u32::try_from(idx).map_err(|_| TgaBinaryError::ValueOverflow("palette index"))?,
            )
            .ok_or(TgaBinaryError::ValueOverflow("palette raw index"))?;
        lookup.entry(*rgba).or_insert(raw_index);
    }

    let bytes_per_index = usize::from(tga.header.pixel_depth.bits() / 8);
    if bytes_per_index == 0 || bytes_per_index > 4 {
        return Err(TgaBinaryError::InvalidHeader(format!(
            "unsupported color-mapped index width: {} bits",
            tga.header.pixel_depth.bits()
        )));
    }
    let max_index = (1_u64 << (bytes_per_index * 8)) - 1;
    let pixel_count = oriented_rgba.len() / 4;
    let mut out = Vec::with_capacity(pixel_count * bytes_per_index);

    for rgba in oriented_rgba.chunks_exact(4) {
        let key = [rgba[0], rgba[1], rgba[2], rgba[3]];
        let Some(raw_index) = lookup.get(&key).copied() else {
            // Keep source-preserving mode vanilla-safe: do not invent or mutate
            // palette entries that were not present in source content.
            return Err(TgaBinaryError::InvalidData(format!(
                "edited RGBA color [{}, {}, {}, {}] is not representable in source palette",
                key[0], key[1], key[2], key[3]
            )));
        };
        if u64::from(raw_index) > max_index {
            return Err(TgaBinaryError::InvalidData(format!(
                "palette index {raw_index} exceeds {}-bit index capacity",
                bytes_per_index * 8
            )));
        }

        let bytes = raw_index.to_le_bytes();
        out.extend_from_slice(&bytes[..bytes_per_index]);
    }

    Ok(out)
}

#[cfg(feature = "tga-source-preserving")]
fn decode_color_map_rgba_palette(
    header: &TgaHeader,
    color_map_bytes: &[u8],
) -> Result<Vec<[u8; 4]>, TgaBinaryError> {
    if !header.has_color_map {
        return Err(TgaBinaryError::InvalidHeader(
            "color-mapped re-encode requires source color-map data".to_string(),
        ));
    }
    let depth = header.color_map_depth.ok_or_else(|| {
        TgaBinaryError::InvalidHeader(
            "color-mapped re-encode requires source color-map depth".to_string(),
        )
    })?;
    let entry_size = usize::from(depth.bits() / 8);
    if entry_size == 0 {
        return Err(TgaBinaryError::InvalidHeader(
            "color-mapped re-encode requires non-zero color-map depth".to_string(),
        ));
    }
    let expected_len = usize::from(header.color_map_len)
        .checked_mul(entry_size)
        .ok_or(TgaBinaryError::ValueOverflow("color-map byte length"))?;
    if color_map_bytes.len() != expected_len {
        return Err(TgaBinaryError::InvalidData(format!(
            "source color-map length mismatch: expected {expected_len}, got {}",
            color_map_bytes.len()
        )));
    }

    let bpp = bits_to_bpp(depth)?;
    let mut out = Vec::with_capacity(usize::from(header.color_map_len));
    for entry in color_map_bytes.chunks_exact(entry_size) {
        let raw = decode_raw_entry(entry)?;
        out.push(decode_raw_color(raw, bpp, header.alpha_channel_depth)?);
    }
    Ok(out)
}

#[cfg(feature = "tga-source-preserving")]
fn bits_to_bpp(bits: TgaBitsPerPixel) -> Result<Bpp, TgaBinaryError> {
    match bits {
        TgaBitsPerPixel::Bits8 => Ok(Bpp::Bits8),
        TgaBitsPerPixel::Bits16 => Ok(Bpp::Bits16),
        TgaBitsPerPixel::Bits24 => Ok(Bpp::Bits24),
        TgaBitsPerPixel::Bits32 => Ok(Bpp::Bits32),
    }
}

#[cfg(feature = "tga-source-preserving")]
fn decode_raw_entry(entry: &[u8]) -> Result<u32, TgaBinaryError> {
    match entry.len() {
        1 => Ok(u32::from(entry[0])),
        2 => Ok(u32::from(u16::from_le_bytes([entry[0], entry[1]]))),
        3 => Ok(u32::from(entry[0]) | (u32::from(entry[1]) << 8) | (u32::from(entry[2]) << 16)),
        4 => Ok(u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]])),
        _ => Err(TgaBinaryError::InvalidHeader(
            "unsupported raw entry width while decoding color map".to_string(),
        )),
    }
}

#[cfg(feature = "tga-source-preserving")]
fn encode_grayscale_image_data(tga: &Tga, oriented_rgba: &[u8]) -> Result<Vec<u8>, TgaBinaryError> {
    let mut out = Vec::with_capacity(oriented_rgba.len());

    for rgba in oriented_rgba.chunks_exact(4) {
        let gray = luma_u8(rgba[0], rgba[1], rgba[2]);
        match tga.header.pixel_depth {
            TgaBitsPerPixel::Bits8 => out.push(gray),
            TgaBitsPerPixel::Bits16 => out.extend_from_slice(&[gray, rgba[3]]),
            TgaBitsPerPixel::Bits24 => out.extend_from_slice(&[gray, gray, gray]),
            TgaBitsPerPixel::Bits32 => out.extend_from_slice(&[gray, gray, gray, rgba[3]]),
        }
    }

    Ok(out)
}

#[cfg(feature = "tga-source-preserving")]
fn luma_u8(r: u8, g: u8, b: u8) -> u8 {
    let luma = u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114;
    ((luma + 500) / 1000) as u8
}

fn resolve_raw_pixel_color(
    raw: &RawTga<'_>,
    source_header: &tinytga::TgaHeader,
    raw_color: u32,
) -> Result<u32, TgaBinaryError> {
    let Some(color_map) = raw.color_map() else {
        return Ok(raw_color);
    };

    let raw_index = usize::try_from(raw_color)
        .map_err(|_| TgaBinaryError::InvalidData("color-map index overflow".to_string()))?;
    let start = usize::from(source_header.color_map_start);
    let length = usize::from(source_header.color_map_len);

    let palette_index = raw_index.checked_sub(start).ok_or_else(|| {
        TgaBinaryError::InvalidData(format!(
            "color-map index {raw_index} below color_map_start {start}"
        ))
    })?;

    if palette_index >= length {
        return Err(TgaBinaryError::InvalidData(format!(
            "color-map index {raw_index} out of range for length {length}"
        )));
    }

    color_map.get_raw(palette_index).ok_or_else(|| {
        TgaBinaryError::InvalidData(format!(
            "missing color-map entry at palette index {palette_index}"
        ))
    })
}

fn decode_raw_color(
    raw_color: u32,
    bpp: Bpp,
    alpha_channel_depth: u8,
) -> Result<[u8; 4], TgaBinaryError> {
    match bpp {
        Bpp::Bits8 => {
            let v = (raw_color & 0xFF) as u8;
            Ok([v, v, v, 255])
        }
        Bpp::Bits16 => {
            let value = raw_color as u16;
            let blue = expand_5bit((value & 0x1F) as u8);
            let green = expand_5bit(((value >> 5) & 0x1F) as u8);
            let red = expand_5bit(((value >> 10) & 0x1F) as u8);
            let alpha = if alpha_channel_depth > 0 && (value & 0x8000) == 0 {
                0
            } else {
                255
            };
            Ok([red, green, blue, alpha])
        }
        Bpp::Bits24 => Ok([
            ((raw_color >> 16) & 0xFF) as u8,
            ((raw_color >> 8) & 0xFF) as u8,
            (raw_color & 0xFF) as u8,
            255,
        ]),
        Bpp::Bits32 => Ok([
            ((raw_color >> 16) & 0xFF) as u8,
            ((raw_color >> 8) & 0xFF) as u8,
            (raw_color & 0xFF) as u8,
            ((raw_color >> 24) & 0xFF) as u8,
        ]),
        _ => Err(TgaBinaryError::InvalidData(
            "unsupported bits-per-pixel value in decoded source data".to_string(),
        )),
    }
}

fn expand_5bit(value: u8) -> u8 {
    (value << 3) | (value >> 2)
}

fn checked_pixel_count(width: usize, height: usize) -> Result<usize, TgaBinaryError> {
    width
        .checked_mul(height)
        .ok_or(TgaBinaryError::ValueOverflow("pixel count"))
}

fn validate_rgba_len(width: u16, height: u16, rgba: &[u8]) -> Result<(), TgaBinaryError> {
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

fn validate_uncompressed_source_size(raw: &RawTga<'_>) -> Result<(), TgaBinaryError> {
    if !matches!(raw.compression(), Compression::Uncompressed) {
        return Ok(());
    }

    let width =
        usize::try_from(raw.size().width).map_err(|_| TgaBinaryError::ValueOverflow("width"))?;
    let height =
        usize::try_from(raw.size().height).map_err(|_| TgaBinaryError::ValueOverflow("height"))?;
    let pixel_count = checked_pixel_count(width, height)?;
    let expected_bytes = pixel_count
        .checked_mul(usize::from(raw.image_data_bpp().bytes()))
        .ok_or(TgaBinaryError::ValueOverflow(
            "uncompressed image data bytes",
        ))?;

    if raw.image_data().len() < expected_bytes {
        return Err(TgaBinaryError::InvalidData(format!(
            "truncated uncompressed image data: expected at least {expected_bytes} bytes, got {}",
            raw.image_data().len()
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_CUBE_TGA: &[u8] = include_bytes!(
        "../../PyKotor/Libraries/PyKotor/tests/test_files/textures/cube/cm_506ond.tga"
    );

    struct TestHeaderSpec {
        color_map_type: u8,
        image_type: u8,
        color_map_start: u16,
        color_map_len: u16,
        color_map_depth: u8,
        width: u16,
        height: u16,
        pixel_depth: u8,
        descriptor: u8,
    }

    fn make_tga_header(spec: TestHeaderSpec) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0]); // id length
        bytes.extend_from_slice(&[spec.color_map_type]);
        bytes.extend_from_slice(&[spec.image_type]);
        bytes.extend_from_slice(&spec.color_map_start.to_le_bytes());
        bytes.extend_from_slice(&spec.color_map_len.to_le_bytes());
        bytes.extend_from_slice(&[spec.color_map_depth]);
        bytes.extend_from_slice(&0_u16.to_le_bytes()); // x origin
        bytes.extend_from_slice(&0_u16.to_le_bytes()); // y origin
        bytes.extend_from_slice(&spec.width.to_le_bytes());
        bytes.extend_from_slice(&spec.height.to_le_bytes());
        bytes.extend_from_slice(&[spec.pixel_depth]);
        bytes.extend_from_slice(&[spec.descriptor]);
        bytes
    }

    #[cfg(feature = "tga-source-preserving")]
    fn make_truevision_footer() -> Vec<u8> {
        let mut footer = Vec::with_capacity(26);
        footer.extend_from_slice(&0_u32.to_le_bytes()); // extension area offset
        footer.extend_from_slice(&0_u32.to_le_bytes()); // developer directory offset
        footer.extend_from_slice(b"TRUEVISION-XFILE.\0");
        footer
    }

    #[test]
    fn parses_pykotor_tga_fixture() {
        let tga = read_tga_from_bytes(PYKOTOR_CUBE_TGA).expect("fixture should parse");

        assert_eq!(tga.header.width, 64);
        assert_eq!(tga.header.height, 384);
        assert_eq!(tga.rgba_pixels.len(), 64 * 384 * 4);
    }

    #[test]
    fn roundtrip_canonical_rgba_tga() {
        let mut tga = Tga::new_rgba(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 128,
            ],
        )
        .expect("create tga");
        tga.image_id = b"kotor-rs".to_vec();

        let bytes = write_tga_to_vec(&tga).expect("write should succeed");
        let parsed = read_tga_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.header.width, 2);
        assert_eq!(parsed.header.height, 2);
        assert_eq!(parsed.image_id, b"kotor-rs");
        assert_eq!(parsed.rgba_pixels, tga.rgba_pixels);

        // Canonical writer emits uncompressed true-color 32bpp top-left.
        assert_eq!(bytes[2], 2);
        assert_eq!(bytes[16], 32);
        assert_eq!(bytes[17], 0x28);
    }

    #[test]
    fn writer_is_deterministic_for_canonical_tga() {
        let mut tga = Tga::new_rgba(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 128,
            ],
        )
        .expect("create tga");
        tga.image_id = b"kotor-rs".to_vec();

        let first = write_tga_to_vec(&tga).expect("first write should succeed");
        let second = write_tga_to_vec(&tga).expect("second write should succeed");
        assert_eq!(first, second, "canonical TGA writer output drifted");
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; 17];
        let err = read_tga_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(
            err,
            TgaBinaryError::Parse(_) | TgaBinaryError::InvalidHeader(_)
        ));
    }

    #[test]
    fn normalizes_bottom_left_origin_to_top_left() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 2,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 2,
            pixel_depth: 24,
            descriptor: 0x00,
        });

        // Stored as bottom row then top row for bottom-left origin.
        bytes.extend_from_slice(&[255, 0, 0]); // blue (BGR)
        bytes.extend_from_slice(&[0, 255, 255]); // yellow (BGR)

        let tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        assert_eq!(tga.rgba_pixels, vec![255, 255, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn normalizes_top_right_origin_to_top_left() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 2,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 2,
            height: 1,
            pixel_depth: 24,
            descriptor: 0x30,
        });

        // Top-right origin: first pixel belongs to the right-most column.
        bytes.extend_from_slice(&[0, 0, 255]); // red (BGR)
        bytes.extend_from_slice(&[0, 255, 0]); // green (BGR)

        let tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        assert_eq!(
            tga.rgba_pixels,
            vec![0, 255, 0, 255, 255, 0, 0, 255],
            "x-axis should be normalized to top-left row-major ordering"
        );
    }

    #[test]
    fn honors_color_map_start_index() {
        // Type 1: uncompressed color-mapped image.
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 1,
            image_type: 1,
            color_map_start: 1,
            color_map_len: 1,
            color_map_depth: 24,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });

        // One palette entry at logical index 1: red in BGR form.
        bytes.extend_from_slice(&[0, 0, 255]);

        // Pixel references logical palette index 1.
        bytes.push(1);

        let tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        assert_eq!(tga.rgba_pixels, vec![255, 0, 0, 255]);
    }

    #[test]
    fn rejects_truncated_uncompressed_pixel_data() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 2,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 2,
            height: 2,
            pixel_depth: 24,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0, 0, 0]); // too short; expected at least 12

        let err = read_tga_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TgaBinaryError::InvalidData(_)));
    }

    #[test]
    fn writer_rejects_mismatched_rgba_length() {
        let tga = Tga {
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
                width: 2,
                height: 2,
                pixel_depth: TgaBitsPerPixel::Bits32,
                image_origin: TgaOrigin::TopLeft,
                alpha_channel_depth: 8,
            },
            image_id: Vec::new(),
            rgba_pixels: vec![0_u8; 3],
            source_sections: None,
        };

        let err = write_tga_to_vec(&tga).expect_err("must fail");
        assert!(matches!(err, TgaBinaryError::InvalidData(_)));
    }

    #[test]
    fn bits_enum_reports_depth_values() {
        assert_eq!(TgaBitsPerPixel::Bits8.bits(), 8);
        assert_eq!(TgaBitsPerPixel::Bits16.bits(), 16);
        assert_eq!(TgaBitsPerPixel::Bits24.bits(), 24);
        assert_eq!(TgaBitsPerPixel::Bits32.bits(), 32);
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_writer_preserves_origin_and_offsets() {
        let mut tga = Tga::new_rgba(
            2,
            1,
            vec![
                255, 0, 0, 255, // left pixel in normalized space
                0, 255, 0, 255, // right pixel in normalized space
            ],
        )
        .expect("create tga");
        tga.header.compression = TgaCompression::Uncompressed;
        tga.header.image_origin = TgaOrigin::TopRight;
        tga.header.x_origin = 7;
        tga.header.y_origin = 11;

        let bytes = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect("source-preserving write should succeed");

        assert_eq!(bytes[2], 2, "expected uncompressed true-color image type");
        assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 7);
        assert_eq!(u16::from_le_bytes([bytes[10], bytes[11]]), 11);
        assert_eq!(bytes[17], 0x38, "expected top-right origin + alpha depth");

        let parsed = read_tga_from_bytes(&bytes).expect("roundtrip parse should succeed");
        assert_eq!(parsed.header.image_origin, TgaOrigin::TopRight);
        assert_eq!(parsed.header.x_origin, 7);
        assert_eq!(parsed.header.y_origin, 11);
        assert_eq!(parsed.rgba_pixels, tga.rgba_pixels);
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_writer_emits_rle_when_source_was_rle() {
        let mut tga = Tga::new_rgba(
            4,
            1,
            vec![
                255, 0, 0, 255, // repeated run
                255, 0, 0, 255, //
                0, 255, 0, 255, // repeated run
                0, 255, 0, 255, //
            ],
        )
        .expect("create tga");
        tga.header.compression = TgaCompression::Rle;
        tga.header.pixel_depth = TgaBitsPerPixel::Bits24;
        tga.header.alpha_channel_depth = 0;

        let bytes = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect("source-preserving write should succeed");

        assert_eq!(bytes[2], 10, "expected RLE true-color image type");
        assert_eq!(bytes[16], 24, "expected 24bpp source-faithful payload");
        assert_eq!(
            bytes[17], 0x20,
            "expected top-left origin with no alpha bits"
        );

        let parsed = read_tga_from_bytes(&bytes).expect("roundtrip parse should succeed");
        assert_eq!(parsed.header.compression, TgaCompression::Rle);
        assert_eq!(parsed.rgba_pixels, tga.rgba_pixels);
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_writer_rejects_color_map_without_source_sections() {
        let mut tga = Tga::new_rgba(1, 1, vec![1, 2, 3, 255]).expect("create tga");
        tga.header.has_color_map = true;
        tga.header.color_map_len = 1;

        let err = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect_err("source-preserving write should reject color-map headers without source data");
        assert!(matches!(err, TgaBinaryError::InvalidHeader(_)));
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_writer_roundtrips_all_origins() {
        let rgba = vec![
            255, 0, 0, 255, // top-left
            0, 255, 0, 255, // top-right
            0, 0, 255, 255, // bottom-left
            255, 255, 0, 255, // bottom-right
        ];

        let cases = [
            (TgaOrigin::BottomLeft, 0x08_u8),
            (TgaOrigin::BottomRight, 0x18_u8),
            (TgaOrigin::TopLeft, 0x28_u8),
            (TgaOrigin::TopRight, 0x38_u8),
        ];

        for (origin, expected_descriptor) in cases {
            let mut tga = Tga::new_rgba(2, 2, rgba.clone()).expect("create tga");
            tga.header.image_origin = origin;
            tga.header.compression = TgaCompression::Uncompressed;

            let bytes = write_tga_to_vec_with_options(
                &tga,
                TgaWriteOptions {
                    output: TgaWriteMode::SourcePreserving,
                },
            )
            .expect("source-preserving write should succeed");

            assert_eq!(
                bytes[17], expected_descriptor,
                "descriptor should match encoded origin bits for {origin:?}"
            );

            let parsed = read_tga_from_bytes(&bytes).expect("roundtrip parse should succeed");
            assert_eq!(parsed.header.image_origin, origin);
            assert_eq!(
                parsed.rgba_pixels, rgba,
                "pixel normalization should be stable"
            );
        }
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_roundtrips_color_mapped_with_footer() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 1,
            image_type: 1,
            color_map_start: 0,
            color_map_len: 2,
            color_map_depth: 24,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0, 0, 255]); // palette entry 0: red
        bytes.extend_from_slice(&[0, 255, 0]); // palette entry 1: green
        bytes.push(1); // pixel index 1 -> green
        bytes.extend_from_slice(&make_truevision_footer());

        let tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        let source = tga
            .source_sections
            .as_ref()
            .expect("source sections should be captured");
        assert_eq!(source.color_map_bytes.len(), 6);
        assert_eq!(source.trailer_bytes.len(), 26);

        let written = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect("source-preserving write should succeed");
        assert_eq!(
            written, bytes,
            "color-map payload and trailer should be re-emitted losslessly"
        );
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_non_true_color_reencodes_palette_representable_edits() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 1,
            image_type: 1,
            color_map_start: 0,
            color_map_len: 2,
            color_map_depth: 24,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0, 0, 255]); // palette entry 0: red
        bytes.extend_from_slice(&[0, 255, 0]); // palette entry 1: green
        bytes.push(0); // pixel initially red

        let mut tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        tga.rgba_pixels = vec![0, 255, 0, 255]; // edited to green (exists in palette)

        let written = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect("palette-representable edit should source-preserving re-encode");
        assert_eq!(
            written[18 + 6],
            1,
            "pixel index should be rewritten to palette entry 1"
        );

        let parsed = read_tga_from_bytes(&written).expect("re-encoded parse should succeed");
        assert_eq!(parsed.rgba_pixels, vec![0, 255, 0, 255]);
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_non_true_color_rejects_unrepresentable_palette_edits() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 1,
            image_type: 1,
            color_map_start: 0,
            color_map_len: 1,
            color_map_depth: 24,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0, 0, 255]); // palette entry 0: red
        bytes.push(0);

        let mut tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        tga.rgba_pixels[0] = 0;

        let err = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect_err("palette-unrepresentable edit should fail source-preserving write");
        assert!(matches!(err, TgaBinaryError::InvalidData(_)));
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_non_true_color_reencodes_grayscale_edits() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 3,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.push(10); // dark grayscale pixel

        let mut tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        tga.rgba_pixels = vec![255, 0, 0, 255]; // edited: bright red

        let written = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect("grayscale edit should source-preserving re-encode");

        let parsed = read_tga_from_bytes(&written).expect("re-encoded parse should succeed");
        assert_eq!(parsed.rgba_pixels.len(), 4);
        assert_eq!(parsed.rgba_pixels[0], parsed.rgba_pixels[1]);
        assert_eq!(parsed.rgba_pixels[1], parsed.rgba_pixels[2]);
        assert_eq!(parsed.rgba_pixels[3], 255);
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_rejects_grayscale_rle_for_vanilla_parity() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 11,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0x80, 0x40]); // one-pixel RLE packet

        let tga = read_tga_from_bytes_with_options(
            &bytes,
            TgaReadOptions {
                input: TgaReadMode::Compatibility,
            },
        )
        .expect("compat parse should succeed");
        let err = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect_err("vanilla-parity source-preserving write should reject type 11");
        assert!(matches!(err, TgaBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn canonical_writer_normalizes_grayscale_rle_to_truecolor_type2() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 11,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0x80, 0x40]); // one-pixel grayscale RLE packet

        let tga = read_tga_from_bytes_with_options(
            &bytes,
            TgaReadOptions {
                input: TgaReadMode::Compatibility,
            },
        )
        .expect("compat parse should succeed");
        let written = write_tga_to_vec(&tga).expect("canonical write should succeed");
        assert_eq!(written[2], 2, "canonical output must use true-color type 2");
        assert_eq!(written[16], 32, "canonical output must use 32bpp");
        assert_eq!(
            written[17], 0x28,
            "canonical output must be top-left with 8-bit alpha"
        );

        let parsed = read_tga_from_bytes(&written).expect("canonical output should parse");
        assert_eq!(parsed.rgba_pixels, tga.rgba_pixels);
    }

    #[test]
    fn canonical_reader_rejects_grayscale_rle_type11() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 11,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0x80, 0x40]);

        let err = read_tga_from_bytes(&bytes).expect_err("canonical parse must fail");
        assert!(matches!(err, TgaBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn compatibility_reader_allows_grayscale_rle_type11() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 11,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0x80, 0x40]);

        let parsed = read_tga_from_bytes_with_options(
            &bytes,
            TgaReadOptions {
                input: TgaReadMode::Compatibility,
            },
        )
        .expect("compat parse must succeed");
        assert_eq!(parsed.rgba_pixels.len(), 4);
    }

    #[test]
    #[cfg(feature = "tga-source-preserving")]
    fn source_preserving_roundtrips_color_mapped_rle_type9() {
        let mut bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 1,
            image_type: 9,
            color_map_start: 0,
            color_map_len: 2,
            color_map_depth: 24,
            width: 1,
            height: 1,
            pixel_depth: 8,
            descriptor: 0x20,
        });
        bytes.extend_from_slice(&[0, 0, 255]); // palette entry 0: red
        bytes.extend_from_slice(&[0, 255, 0]); // palette entry 1: green
        bytes.extend_from_slice(&[0x80, 0x01]); // one-pixel RLE packet (index=1)

        let tga = read_tga_from_bytes(&bytes).expect("parse should succeed");
        let written = write_tga_to_vec_with_options(
            &tga,
            TgaWriteOptions {
                output: TgaWriteMode::SourcePreserving,
            },
        )
        .expect("source-preserving write should succeed");

        assert_eq!(
            written, bytes,
            "type 9 payload should pass through unchanged"
        );
    }
}
