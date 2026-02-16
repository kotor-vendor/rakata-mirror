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
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (128 bytes)           |
//! +------------------------------+ 0x0080
//! | Texture payload              |
//! | (mip/layer data)             |
//! +------------------------------+
//! | Optional TXI footer bytes    |
//! +------------------------------+
//! ```
//!
//! ## Header (128 bytes)
//! ```text
//! 0x00..0x04  data_size      (u32 LE)
//! 0x04..0x08  alpha_test     (f32 LE)
//! 0x08..0x0A  width          (u16 LE)
//! 0x0A..0x0C  height         (u16 LE)
//! 0x0C..0x0D  pixel_type     (u8)
//! 0x0D..0x0E  mipmap_count   (u8)
//! 0x0E..0x80  reserved       (114 bytes)
//! ```

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use kotor_core::{encode_text, DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{self, DecodeBinary, EncodeBinary};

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
        // K1 engine evidence confirms header flag-byte mapping:
        // - bit0 -> code 1
        // - bit1 -> code 3
        // - bit2 -> code 4
        // (`CAuroraProcessedTexture::ReadProcessedTextureHeader`,
        //  `CResTPC::GetTPCAttrib` in `swkotor.exe`).
        //
        // Supported matrix is intentionally explicit and canonical-K1 scoped:
        // - uncompressed: pixel_type 1/2/4
        // - compressed: pixel_type 2/4
        // Unknown values are rejected to avoid silent misclassification;
        // expand only when new fixture/native evidence is available.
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
        kotor_core::decode_text(&self.txi_footer, TextEncoding::Windows1252)
    }

    /// Decodes the trailing TXI footer as strict Windows-1252 text.
    pub fn txi_text_strict(&self) -> Result<String, DecodeTextError> {
        kotor_core::decode_text_strict(&self.txi_footer, TextEncoding::Windows1252)
    }

    /// Replaces trailing TXI footer bytes from Windows-1252 text.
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

/// Reads TPC data from a reader.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_tpc<R: Read>(reader: &mut R) -> Result<Tpc, TpcBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    crate::trace_debug!(bytes_len = bytes.len(), "read tpc bytes from reader");
    read_tpc_from_bytes(&bytes)
}

/// Reads TPC data from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_tpc_from_bytes(bytes: &[u8]) -> Result<Tpc, TpcBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(TpcBinaryError::InvalidHeader(
            "file smaller than TPC header".into(),
        ));
    }

    let header = read_header(bytes)?;
    let remaining = &bytes[FILE_HEADER_SIZE..];
    let payload_size = expected_payload_size(&header)?;

    if payload_size > remaining.len() {
        return Err(TpcBinaryError::InvalidHeader(format!(
            "payload exceeds file bounds: expected {payload_size} bytes, available {}",
            remaining.len()
        )));
    }

    let payload = remaining[..payload_size].to_vec();
    let txi_footer = remaining[payload_size..].to_vec();

    let tpc = Tpc::new(header, payload, txi_footer);
    crate::trace_debug!(
        pixel_type = tpc.header.pixel_type,
        mipmap_count = tpc.header.mipmap_count,
        payload_len = tpc.payload.len(),
        txi_footer_len = tpc.txi_footer.len(),
        "parsed tpc from bytes"
    );
    Ok(tpc)
}

/// Writes TPC data to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(
        level = "debug",
        skip(writer, tpc),
        fields(pixel_type = tpc.header.pixel_type, mipmap_count = tpc.header.mipmap_count)
    )
)]
pub fn write_tpc<W: Write>(writer: &mut W, tpc: &Tpc) -> Result<(), TpcBinaryError> {
    let expected_payload_size = expected_payload_size(&tpc.header)?;
    if expected_payload_size != tpc.payload.len() {
        return Err(TpcBinaryError::InvalidData(format!(
            "payload length mismatch: expected {expected_payload_size}, got {}",
            tpc.payload.len()
        )));
    }

    write_header(writer, &tpc.header)?;
    writer.write_all(&tpc.payload)?;
    writer.write_all(&tpc.txi_footer)?;
    crate::trace_debug!(
        payload_len = tpc.payload.len(),
        txi_footer_len = tpc.txi_footer.len(),
        "wrote tpc to writer"
    );
    Ok(())
}

/// Serializes TPC data to a byte vector.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(
        level = "debug",
        skip(tpc),
        fields(pixel_type = tpc.header.pixel_type, mipmap_count = tpc.header.mipmap_count)
    )
)]
pub fn write_tpc_to_vec(tpc: &Tpc) -> Result<Vec<u8>, TpcBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_tpc(&mut cursor, tpc)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized tpc to vec");
    Ok(bytes)
}

fn read_header(bytes: &[u8]) -> Result<TpcHeader, TpcBinaryError> {
    let data_size = binary::read_u32(bytes, 0).map_err(layout_error_as_header)?;
    let alpha_test = binary::read_f32(bytes, 4).map_err(layout_error_as_header)?;
    let width = binary::read_u16(bytes, 8).map_err(layout_error_as_header)?;
    let height = binary::read_u16(bytes, 10).map_err(layout_error_as_header)?;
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
    writer.write_all(&header.alpha_test.to_le_bytes())?;
    binary::write_u16(writer, header.width)?;
    binary::write_u16(writer, header.height)?;
    writer.write_all(&[header.pixel_type])?;
    writer.write_all(&[header.mipmap_count])?;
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

fn layout_error_as_header(error: binary::BinaryLayoutError) -> TpcBinaryError {
    TpcBinaryError::InvalidHeader(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_header(
        data_size: u32,
        width: u16,
        height: u16,
        pixel_type: u8,
        mipmap_count: u8,
    ) -> TpcHeader {
        TpcHeader {
            data_size,
            alpha_test: 0.5,
            width,
            height,
            pixel_type,
            mipmap_count,
            reserved: [0_u8; RESERVED_SIZE],
        }
    }

    #[test]
    fn roundtrip_synthetic_uncompressed_tpc_with_txi_footer() {
        let header = make_header(0, 4, 2, 4, 1);
        let payload: Vec<u8> = (0_u8..32).collect();
        let txi_footer = b"mipmap 0\ncube 1".to_vec();
        let tpc = Tpc::new(header, payload, txi_footer);

        let bytes = write_tpc_to_vec(&tpc).expect("write should succeed");
        let parsed = read_tpc_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed, tpc);
        assert_eq!(parsed.txi_text(), "mipmap 0\ncube 1");
        assert_eq!(
            parsed.known_pixel_format(),
            Some(TpcHeaderPixelFormat::Rgba)
        );
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_tpc() {
        let header = make_header(0, 4, 2, 4, 1);
        let payload: Vec<u8> = (0_u8..32).collect();
        let txi_footer = b"mipmap 0\ncube 1".to_vec();
        let tpc = Tpc::new(header, payload, txi_footer);

        let first = write_tpc_to_vec(&tpc).expect("first write should succeed");
        let second = write_tpc_to_vec(&tpc).expect("second write should succeed");
        assert_eq!(first, second, "canonical TPC writer output drifted");
    }

    #[test]
    fn parses_compressed_cubemap_payload() {
        let header = make_header(8, 4, 24, 2, 1);
        let payload = vec![0xAA; 48];
        let tpc = Tpc::new(header, payload, Vec::new());

        let bytes = write_tpc_to_vec(&tpc).expect("write should succeed");
        let parsed = read_tpc_from_bytes(&bytes).expect("read should succeed");

        assert!(parsed.is_cube_map());
        assert_eq!(parsed.payload.len(), 48);
        assert_eq!(
            parsed.known_pixel_format(),
            Some(TpcHeaderPixelFormat::Dxt1)
        );
    }

    #[test]
    fn rejects_unknown_pixel_type() {
        let header = make_header(0, 4, 4, 9, 1);
        let mut bytes = Vec::new();
        write_header(&mut bytes, &header).expect("header write");
        bytes.extend_from_slice(&[0_u8; 16]);

        let err = read_tpc_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TpcBinaryError::UnsupportedPixelType(_)));
    }

    #[test]
    fn rejects_uncompressed_pixel_type_twelve() {
        let header = make_header(0, 4, 4, 12, 1);
        let mut bytes = Vec::new();
        write_header(&mut bytes, &header).expect("header write");
        bytes.extend_from_slice(&[0_u8; 64]);

        let err = read_tpc_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TpcBinaryError::UnsupportedPixelType(_)));
    }

    #[test]
    fn rejects_truncated_header_or_payload() {
        let err = read_tpc_from_bytes(&[]).expect_err("must fail");
        assert!(matches!(err, TpcBinaryError::InvalidHeader(_)));
        let err = read_tpc_from_bytes(&vec![0_u8; FILE_HEADER_SIZE - 1]).expect_err("must fail");
        assert!(matches!(err, TpcBinaryError::InvalidHeader(_)));

        let header = make_header(0, 4, 4, 4, 1);
        let tpc = Tpc::new(header, vec![0_u8; 63], Vec::new());
        let err = write_tpc_to_vec(&tpc).expect_err("must fail");
        assert!(matches!(err, TpcBinaryError::InvalidData(_)));
    }

    #[test]
    fn writer_validates_payload_size() {
        let header = make_header(8, 4, 4, 2, 2);
        let tpc = Tpc::new(header, vec![0_u8; 8], Vec::new());
        let err = write_tpc_to_vec(&tpc).expect_err("must fail");
        assert!(matches!(err, TpcBinaryError::InvalidData(_)));
    }

    #[test]
    fn pixel_format_code_mapping_matches_supported_matrix() {
        let supported = [
            ((false, 1_u8), TpcHeaderPixelFormat::Greyscale),
            ((false, 2_u8), TpcHeaderPixelFormat::Rgb),
            ((false, 4_u8), TpcHeaderPixelFormat::Rgba),
            ((true, 2_u8), TpcHeaderPixelFormat::Dxt1),
            ((true, 4_u8), TpcHeaderPixelFormat::Dxt5),
        ];

        for ((compressed, pixel_type), expected) in supported {
            let code = TpcPixelFormatCode {
                compressed,
                pixel_type,
            };
            assert_eq!(code.known_format(), Some(expected));
        }

        let unsupported = [
            (false, 12_u8),
            (true, 1_u8),
            (true, 12_u8),
            (false, 9_u8),
            (true, 9_u8),
        ];
        for (compressed, pixel_type) in unsupported {
            let code = TpcPixelFormatCode {
                compressed,
                pixel_type,
            };
            assert_eq!(code.known_format(), None);
        }
    }

    #[test]
    fn compressed_pixel_type_four_maps_to_dxt5() {
        let header = make_header(16, 4, 4, 4, 1);
        let tpc = Tpc::new(header, vec![0_u8; 16], Vec::new());
        let bytes = write_tpc_to_vec(&tpc).expect("write should succeed");
        let parsed = read_tpc_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(
            parsed.known_pixel_format(),
            Some(TpcHeaderPixelFormat::Dxt5)
        );
    }

    #[test]
    fn uncompressed_shifted_zero_mips_contribute_no_extra_bytes() {
        let header = make_header(0, 1, 1, 1, 4);
        // K1 behavior: 1x1 base contributes 1 byte, later shifted mip levels
        // become 0x0 and contribute 0 bytes.
        let tpc = Tpc::new(header, vec![0_u8; 1], Vec::new());
        let bytes = write_tpc_to_vec(&tpc).expect("write should succeed");
        let parsed = read_tpc_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.payload.len(), 1);
    }

    #[test]
    fn compressed_shifted_zero_mips_contribute_no_extra_blocks() {
        let header = make_header(8, 4, 4, 2, 4);
        // K1 behavior for DXT1 with 4 mips and 4x4 base:
        // base=8, mip1(2x2)=8, mip2(1x1)=8, mip3(0x0)=0 => total 24.
        let tpc = Tpc::new(header, vec![0_u8; 24], Vec::new());
        let bytes = write_tpc_to_vec(&tpc).expect("write should succeed");
        let parsed = read_tpc_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.payload.len(), 24);
    }

    #[test]
    fn rejects_additional_unknown_pixel_type_values() {
        for (compressed, pixel_type) in [
            (false, 0_u8),
            (false, 3_u8),
            (false, 5_u8),
            (false, 8_u8),
            (true, 0_u8),
            (true, 1_u8),
            (true, 3_u8),
            (true, 5_u8),
            (true, 12_u8),
        ] {
            let code = TpcPixelFormatCode {
                compressed,
                pixel_type,
            };
            assert_eq!(code.known_format(), None);
        }
    }
}
