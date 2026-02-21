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
//!   (confirmed Ghidra evidence — see `docs/notes/evidence_log.md`).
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

/// Reads TGA data from a reader.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_tga<R: Read>(reader: &mut R) -> Result<Tga, TgaBinaryError> {
    read_tga_with_options(reader, TgaReadOptions::default())
}

/// Reads TGA data from a reader with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader, options))
)]
pub fn read_tga_with_options<R: Read>(
    reader: &mut R,
    options: TgaReadOptions,
) -> Result<Tga, TgaBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_tga_from_bytes_with_options(&bytes, options)
}

/// Reads TGA data from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_tga_from_bytes(bytes: &[u8]) -> Result<Tga, TgaBinaryError> {
    read_tga_from_bytes_with_options(bytes, TgaReadOptions::default())
}

/// Reads TGA data from bytes with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes, options), fields(bytes_len = bytes.len()))
)]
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
            "canonical K1 reader requires true-color RLE payloads to be 24 or 32-bit".to_string(),
        ));
    }

    Ok(())
}

/// Writes TGA data to a writer.
///
/// If parse-time source sections are available and pixels are unmodified,
/// the 18-byte header and all raw image sections are re-emitted verbatim
/// (lossless passthrough). Otherwise output is canonicalized to uncompressed
/// true-color 32-bit BGRA with top-left origin and 8-bit alpha.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, tga))
)]
pub fn write_tga<W: Write>(writer: &mut W, tga: &Tga) -> Result<(), TgaBinaryError> {
    validate_rgba_len(tga.header.width, tga.header.height, &tga.rgba_pixels)?;

    if let Some(sections) = &tga.source_sections {
        if sections.rgba_snapshot == tga.rgba_pixels {
            writer.write_all(&sections.raw_header)?;
            writer.write_all(&tga.image_id)?;
            writer.write_all(&sections.color_map_bytes)?;
            writer.write_all(&sections.image_data_bytes)?;
            writer.write_all(&sections.trailer_bytes)?;
            return Ok(());
        }
    }

    write_tga_canonical(writer, tga)
}

/// Serializes TGA data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(tga)))]
pub fn write_tga_to_vec(tga: &Tga) -> Result<Vec<u8>, TgaBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_tga(&mut cursor, tga)?;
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

fn extract_source_sections(
    bytes: &[u8],
    source_header: &tinytga::TgaHeader,
    raw: &RawTga<'_>,
    rgba: &[u8],
) -> Result<TgaSourceSections, TgaBinaryError> {
    const TGA_HEADER_LEN: usize = 18;

    if bytes.len() < TGA_HEADER_LEN {
        return Err(TgaBinaryError::InvalidData(
            "source too short to extract 18-byte header".to_string(),
        ));
    }
    let mut raw_header = [0u8; 18];
    raw_header.copy_from_slice(&bytes[..TGA_HEADER_LEN]);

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
        raw_header,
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

    const PYKOTOR_CUBE_TGA: &[u8] = include_bytes!("../../../fixtures/textures/cube/cm_506ond.tga");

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
        tga.image_id = b"rakata-rs".to_vec();

        let bytes = write_tga_to_vec(&tga).expect("write should succeed");
        let parsed = read_tga_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.header.width, 2);
        assert_eq!(parsed.header.height, 2);
        assert_eq!(parsed.image_id, b"rakata-rs");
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
        tga.image_id = b"rakata-rs".to_vec();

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
    fn lossless_passthrough_when_pixels_unmodified() {
        // Parse a non-canonical bottom-left 24bpp TGA.
        let mut src_bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 2,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 1,
            pixel_depth: 24,
            descriptor: 0x00, // bottom-left origin, non-canonical
        });
        src_bytes.extend_from_slice(&[0, 0, 255]); // one pixel: blue BGR

        let tga = read_tga_from_bytes(&src_bytes).expect("parse should succeed");
        // Pixels unmodified — writer must emit source bytes verbatim.
        let written = write_tga_to_vec(&tga).expect("write should succeed");
        assert_eq!(
            written, src_bytes,
            "lossless passthrough must reproduce source bytes exactly when pixels are unmodified"
        );
    }

    #[test]
    fn canonical_output_when_pixels_edited() {
        // Parse a non-canonical bottom-left 24bpp TGA, then edit a pixel.
        let mut src_bytes = make_tga_header(TestHeaderSpec {
            color_map_type: 0,
            image_type: 2,
            color_map_start: 0,
            color_map_len: 0,
            color_map_depth: 0,
            width: 1,
            height: 1,
            pixel_depth: 24,
            descriptor: 0x00, // non-canonical bottom-left
        });
        src_bytes.extend_from_slice(&[0, 0, 255]);

        let mut tga = read_tga_from_bytes(&src_bytes).expect("parse should succeed");
        tga.rgba_pixels[0] = 0; // edit pixel — triggers canonical output

        let written = write_tga_to_vec(&tga).expect("write should succeed");
        // Canonical: image_type=2, pixel_depth=32, descriptor=0x28 (top-left, 8-bit alpha).
        assert_eq!(written[2], 2, "canonical output must use image_type 2");
        assert_eq!(written[16], 32, "canonical output must use 32bpp");
        assert_eq!(
            written[17], 0x28,
            "canonical output must be top-left with 8-bit alpha"
        );
        assert_ne!(
            written, src_bytes,
            "edited output must not equal source bytes"
        );
    }

    #[test]
    fn unmodified_compat_tga_passes_through_losslessly() {
        // Verify lossless passthrough also applies to compatibility-mode parsed TGAs.
        // When pixels are unmodified, the writer emits source bytes verbatim regardless
        // of how (or in what mode) the TGA was originally parsed.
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
        let written = write_tga_to_vec(&tga).expect("write should succeed");
        assert_eq!(
            written, bytes,
            "unmodified compat-mode TGA must be re-emitted verbatim"
        );
    }

    #[test]
    fn edited_compat_tga_uses_canonical_output() {
        // When pixels ARE edited after a compat-mode parse, writer falls back to canonical.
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

        let mut tga = read_tga_from_bytes_with_options(
            &bytes,
            TgaReadOptions {
                input: TgaReadMode::Compatibility,
            },
        )
        .expect("compat parse should succeed");
        tga.rgba_pixels[0] ^= 1; // edit a pixel — triggers canonical output

        let written = write_tga_to_vec(&tga).expect("write should succeed");
        assert_eq!(written[2], 2, "canonical output must use true-color type 2");
        assert_eq!(written[16], 32, "canonical output must use 32bpp");
        assert_eq!(
            written[17], 0x28,
            "canonical output must be top-left with 8-bit alpha"
        );

        let parsed = read_tga_from_bytes(&written).expect("canonical output should parse");
        assert_eq!(parsed.rgba_pixels.len(), tga.rgba_pixels.len());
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
}
