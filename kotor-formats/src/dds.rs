//! DDS (DirectDraw Surface) reader and writer.
//!
//! This module provides container-level support for KotOR-era legacy DDS files.
//! Parsing and serialization are backed by `ddsfile`, but the public API is kept
//! focused on D3D9-era headers and formats that KotOR actually uses.
//!
//! ## KotOR Notes
//! - KotOR-era DDS files use the standard `DDS ` container header.
//! - Common KotOR texture compression formats are DXT1/DXT3/DXT5.
//! - DX10 extension headers are intentionally rejected in this module.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Magic "DDS " (4 bytes)      |
//! +------------------------------+
//! | Header (124 bytes)           |
//! +------------------------------+
//! | Surface payload bytes        |
//! +------------------------------+
//! ```

use std::fmt::{Display, Formatter};
use std::io::{Cursor, Read, Write};

use ddsfile::{Caps2, D3DFormat, Dds as DdsFile, Error, Header, NewD3dParams};

use crate::binary::{DecodeBinary, EncodeBinary};

/// DDS D3D-format enum re-export.
pub type DdsD3dFormat = D3DFormat;
/// DDS caps2 bitflag re-export.
pub type DdsCaps2 = Caps2;
/// Constructor parameter set for D3D-style DDS creation.
pub type DdsNewD3dParams = NewD3dParams;

/// In-memory DDS container.
#[derive(Debug, Clone)]
pub struct Dds {
    /// Standard DDS header.
    pub header: Header,
    /// Raw surface payload bytes.
    pub data: Vec<u8>,
}

impl Dds {
    /// Creates a DDS container with a D3D format.
    pub fn new_d3d(params: DdsNewD3dParams) -> Result<Self, DdsBinaryError> {
        let dds = DdsFile::new_d3d(params).map_err(DdsBinaryError::from)?;
        Ok(Self::from_ddsfile(dds))
    }

    /// Returns the image width from the DDS header.
    pub fn width(&self) -> u32 {
        self.header.width
    }

    /// Returns the image height from the DDS header.
    pub fn height(&self) -> u32 {
        self.header.height
    }

    /// Returns depth for 3D textures; defaults to `1` for 2D textures.
    pub fn depth(&self) -> u32 {
        self.header.depth.unwrap_or(1)
    }

    /// Returns the mipmap level count (at least `1`).
    pub fn mipmap_levels(&self) -> u32 {
        self.header.mip_map_count.unwrap_or(1)
    }

    /// Returns the array-layer count derived from headers.
    pub fn array_layers(&self) -> u32 {
        if self.header.caps2.contains(Caps2::CUBEMAP) {
            6
        } else {
            1
        }
    }

    /// Returns whether the container is marked as a cubemap.
    pub fn is_cubemap(&self) -> bool {
        self.header.caps2.contains(Caps2::CUBEMAP)
    }

    /// Returns the parsed D3D format when representable from the legacy pixel format fields.
    pub fn d3d_format(&self) -> Option<DdsD3dFormat> {
        D3DFormat::try_from_pixel_format(&self.header.spf)
    }

    fn from_ddsfile(dds: DdsFile) -> Self {
        Self {
            header: dds.header,
            data: dds.data,
        }
    }

    fn to_ddsfile(&self) -> DdsFile {
        DdsFile {
            header: self.header.clone(),
            header10: None,
            data: self.data.clone(),
        }
    }
}

impl DecodeBinary for Dds {
    type Error = DdsBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_dds_from_bytes(bytes)
    }
}

impl EncodeBinary for Dds {
    type Error = DdsBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_dds_to_vec(self)
    }
}

/// Errors produced while parsing or serializing DDS data.
#[derive(Debug)]
pub enum DdsBinaryError {
    /// I/O read/write failure.
    Io(std::io::Error),
    /// DDS parser/writer error from `ddsfile`.
    Ddsfile(Error),
    /// Header/body layout is invalid.
    InvalidHeader(String),
}

impl Display for DdsBinaryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::Ddsfile(err) => write!(f, "DDS parse/write error: {err}"),
            Self::InvalidHeader(msg) => write!(f, "invalid DDS header: {msg}"),
        }
    }
}

impl std::error::Error for DdsBinaryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Ddsfile(err) => Some(err),
            Self::InvalidHeader(_) => None,
        }
    }
}

impl From<std::io::Error> for DdsBinaryError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<Error> for DdsBinaryError {
    fn from(value: Error) -> Self {
        match value {
            Error::Io(error) => Self::Io(error),
            other => Self::Ddsfile(other),
        }
    }
}

/// Reads DDS data from a reader.
pub fn read_dds<R: Read>(reader: &mut R) -> Result<Dds, DdsBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_dds_from_bytes(&bytes)
}

/// Reads DDS data from bytes.
pub fn read_dds_from_bytes(bytes: &[u8]) -> Result<Dds, DdsBinaryError> {
    if !bytes.starts_with(b"DDS ") {
        // TODO(dds-parity): Support BioWare legacy DDS variant parsing once fixture-backed
        // behavior and compatibility goals are established.
        return Err(DdsBinaryError::InvalidHeader(
            "missing standard DDS magic (`DDS `)".to_string(),
        ));
    }

    if has_dx10_extension_header(bytes) {
        return Err(DdsBinaryError::InvalidHeader(
            "DX10 extension headers are unsupported for KotOR-focused DDS handling".to_string(),
        ));
    }

    let dds = DdsFile::read(Cursor::new(bytes)).map_err(DdsBinaryError::from)?;
    if dds.header10.is_some() {
        return Err(DdsBinaryError::InvalidHeader(
            "DX10 extension headers are unsupported for KotOR-focused DDS handling".to_string(),
        ));
    }

    Ok(Dds::from_ddsfile(dds))
}

/// Writes DDS data to a writer.
pub fn write_dds<W: Write>(writer: &mut W, dds: &Dds) -> Result<(), DdsBinaryError> {
    dds.to_ddsfile().write(writer).map_err(DdsBinaryError::from)
}

/// Serializes DDS data to a byte vector.
pub fn write_dds_to_vec(dds: &Dds) -> Result<Vec<u8>, DdsBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_dds(&mut cursor, dds)?;
    Ok(cursor.into_inner())
}

const DDS_DDPF_FLAGS_OFFSET: usize = 84;
const DDS_DDPF_FOURCC_OFFSET: usize = 88;
const DDPF_FOURCC_FLAG: u32 = 0x4;

fn has_dx10_extension_header(bytes: &[u8]) -> bool {
    if bytes.len() < DDS_DDPF_FOURCC_OFFSET + 4 {
        return false;
    }

    let flags = u32::from_le_bytes([
        bytes[DDS_DDPF_FLAGS_OFFSET],
        bytes[DDS_DDPF_FLAGS_OFFSET + 1],
        bytes[DDS_DDPF_FLAGS_OFFSET + 2],
        bytes[DDS_DDPF_FLAGS_OFFSET + 3],
    ]);
    let fourcc = &bytes[DDS_DDPF_FOURCC_OFFSET..DDS_DDPF_FOURCC_OFFSET + 4];
    flags & DDPF_FOURCC_FLAG != 0 && fourcc == b"DX10"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_synthetic_d3d_dxt1_dds() {
        let mut dds = Dds::new_d3d(DdsNewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: D3DFormat::DXT1,
            mipmap_levels: Some(1),
            caps2: None,
        })
        .expect("create DXT1 DDS");

        dds.data.copy_from_slice(&[0x11; 8]);

        let bytes = write_dds_to_vec(&dds).expect("write should succeed");
        let parsed = read_dds_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.width(), 4);
        assert_eq!(parsed.height(), 4);
        assert_eq!(parsed.mipmap_levels(), 1);
        assert_eq!(parsed.d3d_format(), Some(D3DFormat::DXT1));
        assert_eq!(parsed.data, dds.data);
    }

    #[test]
    fn supports_common_kotor_dxt_formats() {
        for format in [D3DFormat::DXT1, D3DFormat::DXT3, D3DFormat::DXT5] {
            let mut dds = Dds::new_d3d(DdsNewD3dParams {
                height: 4,
                width: 4,
                depth: None,
                format,
                mipmap_levels: Some(1),
                caps2: None,
            })
            .expect("create D3D DDS");

            dds.data.fill(0x7F);
            let bytes = write_dds_to_vec(&dds).expect("write should succeed");
            let parsed = read_dds_from_bytes(&bytes).expect("read should succeed");

            assert_eq!(parsed.d3d_format(), Some(format));
            assert_eq!(parsed.data, dds.data);
        }
    }

    #[test]
    fn reports_cubemap_from_caps2() {
        let dds = Dds::new_d3d(DdsNewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: D3DFormat::DXT1,
            mipmap_levels: Some(1),
            caps2: Some(Caps2::CUBEMAP | Caps2::CUBEMAP_ALLFACES),
        })
        .expect("create cubemap DDS");

        assert!(dds.is_cubemap());
        assert_eq!(dds.array_layers(), 6);
    }

    #[test]
    fn rejects_missing_dds_magic() {
        let err = read_dds_from_bytes(&[0_u8; 16]).expect_err("must fail");
        assert!(matches!(err, DdsBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn decode_encode_traits_roundtrip() {
        let dds = Dds::new_d3d(DdsNewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: D3DFormat::DXT1,
            mipmap_levels: Some(1),
            caps2: None,
        })
        .expect("create DDS");

        let bytes = dds.encode_binary().expect("encode");
        let decoded = Dds::decode_binary(&bytes).expect("decode");

        assert_eq!(decoded.width(), 4);
        assert_eq!(decoded.height(), 4);
        assert_eq!(decoded.d3d_format(), Some(D3DFormat::DXT1));
        assert_eq!(decoded.data.len(), dds.data.len());
    }

    #[test]
    fn rejects_unsupported_extension_header() {
        let dds = Dds::new_d3d(DdsNewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: D3DFormat::DXT1,
            mipmap_levels: Some(1),
            caps2: None,
        })
        .expect("create DDS");
        let mut bytes = write_dds_to_vec(&dds).expect("write should succeed");

        bytes[DDS_DDPF_FLAGS_OFFSET..DDS_DDPF_FLAGS_OFFSET + 4]
            .copy_from_slice(&DDPF_FOURCC_FLAG.to_le_bytes());
        bytes[DDS_DDPF_FOURCC_OFFSET..DDS_DDPF_FOURCC_OFFSET + 4].copy_from_slice(b"DX10");

        let err =
            read_dds_from_bytes(&bytes).expect_err("unsupported DDS extension header must fail");
        assert!(matches!(err, DdsBinaryError::InvalidHeader(_)));
    }
}
