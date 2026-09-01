//! DDS binary reader.

use std::io::{Cursor, Read};

use ddsfile::{D3DFormat, Dds as DdsFile, NewD3dParams};

use crate::binary;

use super::{
    validate_canonical_standard_d3d_format, CResDdsHeader, Dds, DdsBinaryError, DdsSourceFlavor,
};

const DDS_DDPF_FLAGS_OFFSET: usize = 84;
const DDS_DDPF_FOURCC_OFFSET: usize = 88;
const DDPF_FOURCC_FLAG: u32 = 0x4;
const CRESDDS_HEADER_SIZE: usize = 20;
const CRESDDS_DXT1_CODE: u8 = 3;
const CRESDDS_DXT5_CODE: u8 = 4;

/// Reads DDS data from a reader.
///
/// # Errors
///
/// [`DdsBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_dds_from_bytes`] reports for the bytes it collected.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_dds<R: Read>(reader: &mut R) -> Result<Dds, DdsBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_dds_from_bytes(&bytes)
}

/// Reads DDS data from bytes.
///
/// # Errors
///
/// [`DdsBinaryError::InvalidHeader`] when `bytes` are neither a standard `DDS `
/// container nor the engine's prefixed variant, and
/// [`DdsBinaryError::Ddsfile`] when the standard header parses as malformed.
/// Which of the two forms was read is recorded on the result, so a round trip
/// re-emits the one it came from.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_dds_from_bytes(bytes: &[u8]) -> Result<Dds, DdsBinaryError> {
    if !bytes.starts_with(b"DDS ") {
        return read_cresdds_header(bytes);
    }

    if has_dx10_extension_header(bytes) {
        return Err(DdsBinaryError::InvalidHeader(
            "DX10 extension headers are unsupported for KotOR-focused DDS handling".into(),
        ));
    }

    let dds = DdsFile::read(Cursor::new(bytes)).map_err(DdsBinaryError::from)?;
    if dds.header10.is_some() {
        return Err(DdsBinaryError::InvalidHeader(
            "DX10 extension headers are unsupported for KotOR-focused DDS handling".into(),
        ));
    }
    let parsed = Dds::from_ddsfile(dds);
    if let Some(format) = parsed.d3d_format() {
        validate_canonical_standard_d3d_format(format)?;
    }
    Ok(parsed)
}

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

fn read_cresdds_header(bytes: &[u8]) -> Result<Dds, DdsBinaryError> {
    if bytes.len() < CRESDDS_HEADER_SIZE {
        return Err(DdsBinaryError::InvalidHeader(
            "missing standard DDS magic (`DDS `) and too short for CResDDS prefix header"
                .to_string(),
        ));
    }

    let width = binary::read_u32(bytes, 0)?;
    let height = binary::read_u32(bytes, 4)?;
    if width == 0 || height == 0 {
        return Err(DdsBinaryError::InvalidHeader(
            "CResDDS prefix dimensions must be non-zero".into(),
        ));
    }
    if !width.is_power_of_two() || !height.is_power_of_two() {
        return Err(DdsBinaryError::InvalidHeader(
            "CResDDS prefix dimensions must be powers of two".into(),
        ));
    }

    // K1 `CResDDS::GetDDSAttrib` reads this as a single byte at +0x08.
    let bytes_per_pixel_code = bytes[8];
    let reserved_gap_bytes = [bytes[9], bytes[10], bytes[11]];
    let format = match bytes_per_pixel_code {
        CRESDDS_DXT1_CODE => D3DFormat::DXT1,
        CRESDDS_DXT5_CODE => D3DFormat::DXT5,
        _ => {
            return Err(DdsBinaryError::InvalidHeader(format!(
                "unsupported CResDDS prefix bytes-per-pixel code: {bytes_per_pixel_code}"
            )));
        }
    };

    let base_level_data_size = binary::read_u32(bytes, 12)?;
    let expected_base_level_size = compressed_mipmap_size(width, height, format)?;
    if base_level_data_size != expected_base_level_size {
        return Err(DdsBinaryError::InvalidHeader(format!(
            "CResDDS prefix base-level size mismatch: header={base_level_data_size}, expected={expected_base_level_size}"
        )));
    }

    let alpha_mean = binary::read_f32(bytes, 16)?;
    let payload = &bytes[CRESDDS_HEADER_SIZE..];
    let mipmap_levels = infer_compressed_mipmap_count(payload.len(), width, height, format)?;

    let mut dds = Dds::new_d3d(NewD3dParams {
        height,
        width,
        depth: None,
        format,
        mipmap_levels: Some(mipmap_levels),
        caps2: None,
    })?;
    if dds.data.len() != payload.len() {
        return Err(DdsBinaryError::InvalidHeader(format!(
            "CResDDS prefix payload size mismatch: expected {} bytes for inferred mip levels, got {}",
            dds.data.len(),
            payload.len()
        )));
    }
    dds.data.copy_from_slice(payload);
    dds.source_flavor = DdsSourceFlavor::CResDds(CResDdsHeader {
        width,
        height,
        bytes_per_pixel_code,
        reserved_gap_bytes,
        base_level_data_size,
        alpha_mean,
    });

    Ok(dds)
}

fn infer_compressed_mipmap_count(
    payload_len: usize,
    mut width: u32,
    mut height: u32,
    format: D3DFormat,
) -> Result<u32, DdsBinaryError> {
    let mut consumed = 0_usize;
    let mut levels = 0_u32;
    loop {
        let level_size =
            usize::try_from(compressed_mipmap_size(width, height, format)?).map_err(|_| {
                DdsBinaryError::InvalidHeader("prefix mip size exceeds host usize".into())
            })?;
        let next = consumed.checked_add(level_size).ok_or_else(|| {
            DdsBinaryError::InvalidHeader("prefix mip size accumulation overflow".into())
        })?;
        if next > payload_len {
            break;
        }
        consumed = next;
        levels += 1;
        if width == 1 && height == 1 {
            break;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }

    if levels == 0 {
        return Err(DdsBinaryError::InvalidHeader(
            "CResDDS prefix payload does not contain enough data for base mip".into(),
        ));
    }
    if consumed != payload_len {
        return Err(DdsBinaryError::InvalidHeader(format!(
            "CResDDS prefix payload size does not align to inferred mip chain: consumed={consumed}, payload={payload_len}"
        )));
    }

    Ok(levels)
}

fn compressed_mipmap_size(
    width: u32,
    height: u32,
    format: D3DFormat,
) -> Result<u32, DdsBinaryError> {
    let block_bytes = match format {
        D3DFormat::DXT1 => 8_u32,
        D3DFormat::DXT5 => 16_u32,
        _ => {
            return Err(DdsBinaryError::InvalidHeader(
                "prefix mip sizing only supports DXT1/DXT5".into(),
            ));
        }
    };
    let blocks_w = width.div_ceil(4).max(1);
    let blocks_h = height.div_ceil(4).max(1);
    blocks_w
        .checked_mul(blocks_h)
        .and_then(|blocks| blocks.checked_mul(block_bytes))
        .ok_or_else(|| DdsBinaryError::InvalidHeader("prefix mip size overflow".into()))
}

#[cfg(test)]
mod tests {
    use ddsfile::{Caps2, D3DFormat, Dds as DdsFile, NewD3dParams};

    use super::*;
    use crate::binary::{DecodeBinary, EncodeBinary};
    use crate::dds::{write_dds_to_vec, DdsNewD3dParams, DdsSourceFlavor};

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
    fn writer_is_deterministic_for_synthetic_dxt1_dds() {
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

        let first = write_dds_to_vec(&dds).expect("first write should succeed");
        let second = write_dds_to_vec(&dds).expect("second write should succeed");
        assert_eq!(first, second, "canonical DDS writer output drifted");
    }

    #[test]
    fn supports_canonical_kotor_dxt_formats() {
        for format in [D3DFormat::DXT1, D3DFormat::DXT5] {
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
    fn rejects_standard_dxt3_on_read() {
        let mut dds = DdsFile::new_d3d(NewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: D3DFormat::DXT3,
            mipmap_levels: Some(1),
            caps2: None,
        })
        .expect("create DXT3 DDS via backend");
        dds.data.fill(0xAB);
        let mut cursor = std::io::Cursor::new(Vec::new());
        dds.write(&mut cursor).expect("serialize backend DDS");
        let bytes = cursor.into_inner();

        let err = read_dds_from_bytes(&bytes).expect_err("canonical reader must reject DXT3");
        assert!(matches!(err, DdsBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_standard_dxt3_on_write() {
        let mut dds = DdsFile::new_d3d(NewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: D3DFormat::DXT3,
            mipmap_levels: Some(1),
            caps2: None,
        })
        .expect("create DXT3 DDS via backend");
        dds.data.fill(0xCD);

        let model = Dds {
            header: dds.header,
            data: dds.data,
            source_flavor: DdsSourceFlavor::Standard,
        };
        let err = write_dds_to_vec(&model).expect_err("canonical writer must reject DXT3");
        assert!(matches!(err, DdsBinaryError::InvalidHeader(_)));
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
    fn rejects_truncated_standard_dds_header() {
        let bytes = b"DDS ".to_vec();
        let err = read_dds_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(
            err,
            DdsBinaryError::InvalidHeader(_) | DdsBinaryError::Ddsfile(_) | DdsBinaryError::Io(_)
        ));
    }

    fn make_cresdds_prefix_header(
        width: u32,
        height: u32,
        bytes_per_pixel_code: u8,
        base_level_data_size: u32,
        alpha_mean: f32,
    ) -> Vec<u8> {
        make_cresdds_prefix_header_with_reserved(
            width,
            height,
            bytes_per_pixel_code,
            [0_u8; 3],
            base_level_data_size,
            alpha_mean,
        )
    }

    fn make_cresdds_prefix_header_with_reserved(
        width: u32,
        height: u32,
        bytes_per_pixel_code: u8,
        reserved_gap_bytes: [u8; 3],
        base_level_data_size: u32,
        alpha_mean: f32,
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(CRESDDS_HEADER_SIZE);
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.push(bytes_per_pixel_code);
        out.extend_from_slice(&reserved_gap_bytes);
        out.extend_from_slice(&base_level_data_size.to_le_bytes());
        out.extend_from_slice(&alpha_mean.to_le_bytes());
        out
    }

    #[test]
    fn parses_cresdds_prefix_dxt1_header_variant() {
        let width = 8_u32;
        let height = 8_u32;
        let base_size = compressed_mipmap_size(width, height, D3DFormat::DXT1).expect("base size");
        let mut bytes = make_cresdds_prefix_header(width, height, 3, base_size, 1.0);
        // 8x8 DXT1 mip chain: 32 + 8 + 8 = 48
        bytes.extend_from_slice(&[0xAA; 48]);

        let parsed = read_dds_from_bytes(&bytes).expect("prefix parse should succeed");
        assert_eq!(parsed.width(), width);
        assert_eq!(parsed.height(), height);
        assert_eq!(parsed.d3d_format(), Some(D3DFormat::DXT1));
        assert_eq!(parsed.mipmap_levels(), 3);
        assert_eq!(parsed.data.len(), 48);
        match parsed.source_flavor {
            DdsSourceFlavor::CResDds(header) => {
                assert_eq!(header.bytes_per_pixel_code, 3);
                assert_eq!(header.reserved_gap_bytes, [0_u8; 3]);
                assert_eq!(header.base_level_data_size, base_size);
                assert_eq!(header.alpha_mean, 1.0);
            }
            DdsSourceFlavor::Standard => panic!("expected prefix flavor"),
        }
    }

    #[test]
    fn parses_cresdds_prefix_dxt5_header_variant() {
        let width = 4_u32;
        let height = 4_u32;
        let base_size = compressed_mipmap_size(width, height, D3DFormat::DXT5).expect("base size");
        let mut bytes = make_cresdds_prefix_header(width, height, 4, base_size, 0.0);
        // 4x4 has one mip in this synthetic payload.
        bytes.extend_from_slice(&[0x11; 16]);

        let parsed = read_dds_from_bytes(&bytes).expect("prefix parse should succeed");
        assert_eq!(parsed.d3d_format(), Some(D3DFormat::DXT5));
        assert_eq!(parsed.mipmap_levels(), 1);
        assert_eq!(parsed.data.len(), 16);
    }

    #[test]
    fn rejects_cresdds_prefix_with_unknown_bpp_code() {
        let mut bytes = make_cresdds_prefix_header(4, 4, 9, 16, 0.0);
        bytes.extend_from_slice(&[0_u8; 16]);

        let err = read_dds_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, DdsBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn parses_cresdds_prefix_with_nonzero_reserved_gap_bytes() {
        let width = 4_u32;
        let height = 4_u32;
        let base_size = compressed_mipmap_size(width, height, D3DFormat::DXT1).expect("base size");
        let mut bytes = make_cresdds_prefix_header_with_reserved(
            width,
            height,
            3,
            [0xAA, 0xBB, 0xCC],
            base_size,
            1.0,
        );
        bytes.extend_from_slice(&[0x42; 8]);

        let parsed = read_dds_from_bytes(&bytes).expect("prefix parse should succeed");
        assert_eq!(parsed.d3d_format(), Some(D3DFormat::DXT1));
        match parsed.source_flavor {
            DdsSourceFlavor::CResDds(header) => {
                assert_eq!(header.bytes_per_pixel_code, 3);
                assert_eq!(header.reserved_gap_bytes, [0xAA, 0xBB, 0xCC]);
            }
            DdsSourceFlavor::Standard => panic!("expected prefix flavor"),
        }
    }

    #[test]
    fn parses_cresdds_prefix_alpha_mean_metadata() {
        let width = 4_u32;
        let height = 4_u32;
        let base_size = compressed_mipmap_size(width, height, D3DFormat::DXT1).expect("base size");
        let mut bytes = make_cresdds_prefix_header(width, height, 3, base_size, 0.625);
        bytes.extend_from_slice(&[0x42; 8]);

        let parsed = read_dds_from_bytes(&bytes).expect("prefix parse should succeed");
        match parsed.source_flavor {
            DdsSourceFlavor::CResDds(header) => {
                assert_eq!(header.alpha_mean, 0.625);
            }
            DdsSourceFlavor::Standard => panic!("expected prefix flavor"),
        }
    }

    #[test]
    fn rejects_cresdds_prefix_non_power_of_two() {
        let mut bytes = make_cresdds_prefix_header(6, 4, 3, 12, 0.0);
        bytes.extend_from_slice(&[0_u8; 12]);

        let err = read_dds_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, DdsBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_cresdds_prefix_payload_size_mismatch() {
        let mut bytes = make_cresdds_prefix_header(8, 8, 3, 32, 1.0);
        // Not aligned to full mip chain.
        bytes.extend_from_slice(&[0x22; 41]);

        let err = read_dds_from_bytes(&bytes).expect_err("must fail");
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
        assert_eq!(decoded.source_flavor, DdsSourceFlavor::Standard);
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
