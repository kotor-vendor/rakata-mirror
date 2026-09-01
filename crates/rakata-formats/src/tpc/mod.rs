//! TPC binary reader and writer.
//!
//! TPC (texture pack container) is KotOR's native texture container format.
//! This module currently focuses on container-level parity: header fields,
//! payload boundaries, and optional trailing TXI footer bytes.
//!
//! ## KotOR Notes
//! - Canonical K1 pixel-type mappings are explicit and enforced.
//! - Unknown pixel-type combinations are rejected by default.
//! - Mip payload sizing follows K1 native shift semantics (`>> 1` per level
//!   without clamping), so extra mip levels after dimensions collapse to zero
//!   contribute zero additional bytes.
//!
//! ## Shape of the container
//!
//! A fixed 128-byte header, the payload immediately after it at `0x80`, and
//! optionally TXI text on the end. Nothing points anywhere. There is also no
//! magic signature, so a `.tpc` is recognised by extension and by its header
//! parsing plausibly.
//!
//! The mip shift semantics noted above are the part worth being careful with:
//! reproducing the engine's unclamped `>> 1` is not pedantry, since a writer
//! that clamps at one produces a payload the engine reads at the wrong offsets
//! from the first collapsed level onward.
//!
//! Byte-level field map in `docs/src/formats/textures/tpc.md`, with the engine's
//! own header read and the reason only DXT1 and DXT5 exist here.

mod reader;
mod writer;

pub use reader::{read_tpc, read_tpc_from_bytes};
pub use writer::{write_tpc, write_tpc_to_vec};

use std::io::Write;
use thiserror::Error;

use rakata_core::{encode_text, DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{self, write_f32, write_u8, DecodeBinary, EncodeBinary};

const FILE_HEADER_SIZE: usize = 128;
const RESERVED_SIZE: usize = 114;
const CUBEMAP_LAYER_COUNT: usize = 6;

/// Header-derived TPC texture payload format classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TpcHeaderPixelFormat {
    /// 8-bit greyscale uncompressed.
    Greyscale,
    /// 24-bit RGB uncompressed.
    Rgb,
    /// 32-bit RGBA uncompressed.
    Rgba,
    /// Block-compressed DXT1.
    Dxt1,
    /// Block-compressed DXT5 payload (16-byte BC3 blocks).
    ///
    /// Engine-native parsing (`CAuroraProcessedTexture::ReadProcessedTextureHeader`,
    /// `CResTPC::GetTPCAttrib`) maps the header flag byte to a `1`/`3`/`4` code and
    /// treats `4` as the 16-byte compressed branch. K1's OpenGL upload path maps
    /// that branch to the S3TC DXT5 internal format (`0x83F3`) with no DXT3
    /// (`0x83F2`) enum observed in the texture format table.
    Dxt5,
}

impl TpcHeaderPixelFormat {
    fn is_compressed(self) -> bool {
        matches!(self, Self::Dxt1 | Self::Dxt5)
    }

    fn bytes_per_pixel(self) -> Option<usize> {
        match self {
            Self::Greyscale => Some(1),
            Self::Rgb => Some(3),
            Self::Rgba => Some(4),
            Self::Dxt1 | Self::Dxt5 => None,
        }
    }

    fn bytes_per_block(self) -> Option<usize> {
        match self {
            Self::Dxt1 => Some(8),
            Self::Dxt5 => Some(16),
            _ => None,
        }
    }
}

/// Raw TPC pixel encoding code derived from `pixel_type` + compression state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TpcPixelFormatCode {
    /// Whether payload is interpreted as compressed (`data_size != 0`).
    pub compressed: bool,
    /// Raw `pixel_type` value from header.
    pub pixel_type: u8,
}

impl TpcPixelFormatCode {
    /// Returns known format mapping when this code is currently supported.
    pub const fn known_format(self) -> Option<TpcHeaderPixelFormat> {
        match (self.compressed, self.pixel_type) {
            (false, 1) => Some(TpcHeaderPixelFormat::Greyscale),
            (false, 2) => Some(TpcHeaderPixelFormat::Rgb),
            (false, 4) => Some(TpcHeaderPixelFormat::Rgba),
            (true, 2) => Some(TpcHeaderPixelFormat::Dxt1),
            (true, 4) => Some(TpcHeaderPixelFormat::Dxt5),
            _ => None,
        }
    }
}

/// TPC header fields.
#[derive(Debug, Clone, PartialEq)]
pub struct TpcHeader {
    /// Data size field at offset `0x00`.
    ///
    /// KotOR uses `0` for uncompressed payloads and non-zero for compressed.
    pub data_size: u32,
    /// Alpha test threshold.
    pub alpha_test: f32,
    /// Stored width.
    pub width: u16,
    /// Stored height.
    pub height: u16,
    /// Raw pixel encoding byte.
    pub pixel_type: u8,
    /// Mipmap level count.
    pub mipmap_count: u8,
    /// Reserved/padding bytes.
    pub reserved: [u8; RESERVED_SIZE],
}

impl TpcHeader {
    /// Returns whether this header represents compressed payload mode.
    pub const fn compressed(&self) -> bool {
        self.data_size != 0
    }

    /// Returns the raw pixel format code.
    pub const fn pixel_format_code(&self) -> TpcPixelFormatCode {
        TpcPixelFormatCode {
            compressed: self.compressed(),
            pixel_type: self.pixel_type,
        }
    }
}

/// In-memory TPC container.
#[derive(Debug, Clone, PartialEq)]
pub struct Tpc {
    /// Parsed header fields.
    pub header: TpcHeader,
    /// Raw texture payload bytes between header and optional TXI footer.
    pub payload: Vec<u8>,
    /// Raw trailing TXI footer bytes.
    pub txi_footer: Vec<u8>,
}

impl Tpc {
    /// Creates a TPC object from explicit parts.
    pub fn new(header: TpcHeader, payload: Vec<u8>, txi_footer: Vec<u8>) -> Self {
        Self {
            header,
            payload,
            txi_footer,
        }
    }

    /// Returns known pixel format if this header code is currently supported.
    pub fn known_pixel_format(&self) -> Option<TpcHeaderPixelFormat> {
        self.header.pixel_format_code().known_format()
    }

    /// Returns `true` when this container encodes a cubemap payload shape.
    pub fn is_cube_map(&self) -> bool {
        let width = usize::from(self.header.width);
        let height = usize::from(self.header.height);
        self.header.compressed()
            && width > 0
            && height % CUBEMAP_LAYER_COUNT == 0
            && (height / CUBEMAP_LAYER_COUNT == width)
    }

    /// Decodes the trailing TXI footer as Windows-1252 text.
    pub fn txi_text(&self) -> String {
        rakata_core::decode_text(&self.txi_footer, TextEncoding::Windows1252)
    }

    /// Decodes the trailing TXI footer as strict Windows-1252 text.
    ///
    /// # Errors
    ///
    /// [`DecodeTextError`] when the footer holds a byte Windows-1252 cannot
    /// represent, naming its index. [`Self::txi_text`] is the lossy reading
    /// for a caller that would rather see replacement characters.
    pub fn txi_text_strict(&self) -> Result<String, DecodeTextError> {
        rakata_core::decode_text_strict(&self.txi_footer, TextEncoding::Windows1252)
    }

    /// Replaces trailing TXI footer bytes from Windows-1252 text.
    ///
    /// # Errors
    ///
    /// [`EncodeTextError`] when `text` holds a character with no Windows-1252
    /// form, naming it. The footer is left as it was in that case.
    pub fn set_txi_text(&mut self, text: &str) -> Result<(), EncodeTextError> {
        self.txi_footer = encode_text(text, TextEncoding::Windows1252)?;
        Ok(())
    }
}

impl DecodeBinary for Tpc {
    type Error = TpcBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_tpc_from_bytes(bytes)
    }
}

impl EncodeBinary for Tpc {
    type Error = TpcBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_tpc_to_vec(self)
    }
}

/// Errors produced while parsing or serializing TPC binary data.
#[derive(Debug, Error)]
pub enum TpcBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header/body layout is invalid or truncated.
    #[error("invalid TPC header: {0}")]
    InvalidHeader(String),
    /// Payload content is structurally invalid.
    #[error("invalid TPC data: {0}")]
    InvalidData(String),
    /// Pixel-type + compression combination is not yet supported.
    #[error(
        "unsupported TPC pixel type: compressed={}, pixel_type={}",
        .0.compressed,
        .0.pixel_type
    )]
    UnsupportedPixelType(TpcPixelFormatCode),
    /// Value cannot fit target integer width.
    #[error("value overflow while handling field `{0}`")]
    ValueOverflow(&'static str),
}

impl From<binary::BinaryLayoutError> for TpcBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}

fn read_header(bytes: &[u8]) -> Result<TpcHeader, TpcBinaryError> {
    let data_size = binary::read_u32(bytes, 0)?;
    let alpha_test = binary::read_f32(bytes, 4)?;
    let width = binary::read_u16(bytes, 8)?;
    let height = binary::read_u16(bytes, 10)?;
    let pixel_type = bytes[12];
    let mipmap_count = bytes[13];
    let mut reserved = [0_u8; RESERVED_SIZE];
    reserved.copy_from_slice(&bytes[14..FILE_HEADER_SIZE]);

    Ok(TpcHeader {
        data_size,
        alpha_test,
        width,
        height,
        pixel_type,
        mipmap_count,
        reserved,
    })
}

fn write_header<W: Write>(writer: &mut W, header: &TpcHeader) -> Result<(), TpcBinaryError> {
    binary::write_u32(writer, header.data_size)?;
    write_f32(writer, header.alpha_test)?;
    binary::write_u16(writer, header.width)?;
    binary::write_u16(writer, header.height)?;
    write_u8(writer, header.pixel_type)?;
    write_u8(writer, header.mipmap_count)?;
    writer.write_all(&header.reserved)?;
    Ok(())
}

fn expected_payload_size(header: &TpcHeader) -> Result<usize, TpcBinaryError> {
    let width = usize::from(header.width);
    let mut height = usize::from(header.height);
    if width == 0 || height == 0 {
        return Err(TpcBinaryError::InvalidHeader(
            "width/height must be non-zero".into(),
        ));
    }

    let mip_levels = usize::from(header.mipmap_count);
    if mip_levels == 0 {
        return Err(TpcBinaryError::InvalidHeader(
            "mipmap_count must be at least 1".into(),
        ));
    }

    let code = header.pixel_format_code();
    let format = code
        .known_format()
        .ok_or(TpcBinaryError::UnsupportedPixelType(code))?;

    let layer_count = if format.is_compressed()
        && height % CUBEMAP_LAYER_COUNT == 0
        && (height / CUBEMAP_LAYER_COUNT == width)
    {
        height /= CUBEMAP_LAYER_COUNT;
        CUBEMAP_LAYER_COUNT
    } else {
        1
    };

    let base_level_size = if format.is_compressed() {
        binary::checked_to_usize(header.data_size, "data_size")
            .map_err(|_| TpcBinaryError::ValueOverflow("data_size"))?
    } else {
        let bpp = format
            .bytes_per_pixel()
            .ok_or_else(|| TpcBinaryError::InvalidHeader("unexpected compressed format".into()))?;
        checked_uncompressed_level_size(width, height, bpp)?
    };

    let mut per_layer_size = base_level_size;
    let mut level_width = width;
    let mut level_height = height;
    for _ in 1..mip_levels {
        // K1 native behavior shifts dimensions each mip level without clamping.
        level_width >>= 1;
        level_height >>= 1;
        per_layer_size = per_layer_size
            .checked_add(mip_level_size(format, level_width, level_height)?)
            .ok_or(TpcBinaryError::ValueOverflow("mip level sum"))?;
    }

    per_layer_size
        .checked_mul(layer_count)
        .ok_or(TpcBinaryError::ValueOverflow("layer size sum"))
}

fn mip_level_size(
    format: TpcHeaderPixelFormat,
    width: usize,
    height: usize,
) -> Result<usize, TpcBinaryError> {
    if let Some(bytes_per_pixel) = format.bytes_per_pixel() {
        return checked_uncompressed_level_size(width, height, bytes_per_pixel);
    }

    let block_size = format
        .bytes_per_block()
        .ok_or_else(|| TpcBinaryError::InvalidHeader("missing block size".into()))?;
    let block_width = width.div_ceil(4);
    let block_height = height.div_ceil(4);
    let block_count = block_width
        .checked_mul(block_height)
        .ok_or(TpcBinaryError::ValueOverflow("block count"))?;
    block_count
        .checked_mul(block_size)
        .ok_or(TpcBinaryError::ValueOverflow("block bytes"))
}

fn checked_uncompressed_level_size(
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
) -> Result<usize, TpcBinaryError> {
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(bytes_per_pixel))
        .ok_or(TpcBinaryError::ValueOverflow("uncompressed level size"))
}
