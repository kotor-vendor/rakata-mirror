//! TPC binary reader.

use std::io::Read;

use super::{expected_payload_size, read_header, Tpc, TpcBinaryError, FILE_HEADER_SIZE};

/// Reads TPC data from a reader.
///
/// # Errors
///
/// [`TpcBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_tpc_from_bytes`] reports for the bytes it collected.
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
///
/// # Errors
///
/// [`TpcBinaryError::InvalidHeader`] when `bytes` are shorter than the header
/// or its declared sizes run past the end,
/// [`TpcBinaryError::UnsupportedPixelType`] for an encoding this reader has no
/// layout for, and [`TpcBinaryError::InvalidData`] when the payload does not
/// match the dimensions the header gives. TPC carries no magic, so a file that
/// is not one fails on its declared sizes rather than on a signature.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tpc::{
        write_header, write_tpc_to_vec, TpcHeader, TpcHeaderPixelFormat, TpcPixelFormatCode,
        RESERVED_SIZE,
    };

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
        let err = read_tpc_from_bytes(&[0_u8; FILE_HEADER_SIZE - 1]).expect_err("must fail");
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
        let tpc = Tpc::new(header, vec![0_u8; 1], Vec::new());
        let bytes = write_tpc_to_vec(&tpc).expect("write should succeed");
        let parsed = read_tpc_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.payload.len(), 1);
    }

    #[test]
    fn compressed_shifted_zero_mips_contribute_no_extra_blocks() {
        let header = make_header(8, 4, 4, 2, 4);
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
