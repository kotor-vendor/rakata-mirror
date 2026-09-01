//! Binary and text format readers/writers for KotOR resources.
//!
//! Modules in this crate are implementation-focused and designed to support
//! deterministic roundtrip behavior.

#![forbid(unsafe_code)]
#![warn(clippy::as_conversions)]
#![deny(missing_docs)]
#![deny(clippy::missing_errors_doc)]

#[cfg(feature = "tracing")]
macro_rules! trace_debug {
    ($($arg:tt)*) => {
        tracing::debug!($($arg)*);
    };
}

#[cfg(not(feature = "tracing"))]
macro_rules! trace_debug {
    ($($arg:tt)*) => {};
}

#[cfg(feature = "tracing")]
macro_rules! trace_warn {
    ($($arg:tt)*) => {
        tracing::warn!($($arg)*);
    };
}

#[cfg(not(feature = "tracing"))]
macro_rules! trace_warn {
    ($($arg:tt)*) => {};
}

pub(crate) use trace_debug;
pub(crate) use trace_warn;

/// Shared vocabulary for the lazy archive indexes.
pub mod archive;
/// BIF archive support.
pub mod bif;
/// Shared binary utilities and lightweight format codec traits.
pub mod binary;
/// BWM/WOK binary walkmesh support.
pub mod bwm;
/// Capability trait for the external references a decoded view resolves.
pub mod content_source;
/// DDS texture-container support.
pub mod dds;
/// One declaration per field, emitting reader, writer and schema entry.
/// Items the `GffModel` derive's generated code names.
pub mod derive_support;
/// ERF-family archive support.
pub mod erf;
/// GFF binary container support.
pub mod gff;
/// Comparing a rewritten GFF tree against its original.
pub mod gff_compare;

pub mod schema;

/// Generates a typed view's reader, writer, schema and `Default` from one
/// declaration per field.
///
/// Re-exported unconditionally so a consumer never names the proc-macro
/// crate. Generated code refers to `::rakata_formats::` paths, so anything
/// deriving this needs `rakata-formats` in scope under its own name.
pub use rakata_formats_derive::GffModel;
/// KEY index support.
pub mod key;
/// LIP binary lip-sync support.
pub mod lip;
/// LTR binary letter-table support.
pub mod ltr;
/// LYT ASCII layout support.
pub mod lyt;
/// MDL binary model support.
pub mod mdl;
/// RIM archive support.
pub mod rim;
/// Bounded, seekable windows over a shared source.
pub mod section_reader;
/// SSF binary sound-set support.
pub mod ssf;
/// TGA texture-image support.
pub mod tga;
/// Talk table (TLK) binary support.
pub mod tlk;
/// TPC binary texture-container support.
pub mod tpc;
/// 2DA binary table support.
pub mod twoda;
/// TXI ASCII texture-info support.
pub mod txi;
/// VIS ASCII visibility support.
pub mod vis;
/// WAV audio container support.
pub mod wav;

/// Reads BIF binary data from a reader at the current stream position.
pub use bif::read_bif;
/// Reads BIF binary data directly from bytes.
pub use bif::read_bif_from_bytes;
/// Writes BIF binary data to an output writer.
pub use bif::write_bif;
/// Serializes BIF binary data into a byte vector.
pub use bif::write_bif_to_vec;
/// In-memory BIF archive type.
pub use bif::Bif;
/// BIF binary parsing/serialization error type.
pub use bif::BifBinaryError;
/// BIF on-disk container kind.
pub use bif::BifContainer;
/// In-memory BIF resource entry type.
pub use bif::BifResource;
/// BIF resource storage-table descriptor.
pub use bif::BifResourceStorage;
/// Trait for decoding format values from byte slices.
pub use binary::DecodeBinary;
/// Trait for encoding format values into byte vectors.
pub use binary::EncodeBinary;
/// Reads BWM data from a reader at the current stream position.
pub use bwm::read_bwm;
/// Reads an ASCII BWM from a reader.
pub use bwm::read_bwm_ascii;
/// Reads BWM data directly from bytes.
pub use bwm::read_bwm_from_bytes;
/// Writes BWM data to an output writer.
pub use bwm::write_bwm;
/// Writes a BWM to an ASCII writer.
pub use bwm::write_bwm_ascii;
/// Serializes BWM data into a byte vector.
pub use bwm::write_bwm_to_vec;
/// In-memory BWM container type.
pub use bwm::Bwm;
/// One AABB-node row.
pub use bwm::BwmAabbNode;
/// One adjacency row.
pub use bwm::BwmAdjacency;
/// BWM ASCII parsing error type.
pub use bwm::BwmAsciiError;
/// BWM binary parsing/serialization error type.
pub use bwm::BwmBinaryError;
/// One edge-transition row.
pub use bwm::BwmEdge;
/// One face row in BWM tables.
pub use bwm::BwmFace;
/// Known walkmesh type values.
pub use bwm::BwmType;
/// Lossless walkmesh-type wrapper.
pub use bwm::BwmTypeCode;
/// Three-dimensional vector value for BWM data.
pub use bwm::BwmVec3;
/// Capability trait for the external references a decoded view resolves.
pub use content_source::ContentSource;
/// A [`ContentSource`] that answers nothing, for a caller with no install.
pub use content_source::NoSource;
/// Reads DDS data from a reader at the current stream position.
pub use dds::read_dds;
/// Reads DDS data directly from bytes.
pub use dds::read_dds_from_bytes;
/// Writes DDS data to an output writer.
pub use dds::write_dds;
/// Serializes DDS data into a byte vector.
pub use dds::write_dds_to_vec;
/// In-memory DDS container type.
pub use dds::Dds;
/// DDS binary parsing/serialization error type.
pub use dds::DdsBinaryError;
/// DDS caps2 bitflag re-export.
pub use dds::DdsCaps2;
/// DDS D3D-format enum re-export.
pub use dds::DdsD3dFormat;
/// Constructor parameter set for D3D DDS creation.
pub use dds::DdsNewD3dParams;
/// Reads ERF-family binary data from a reader at the current stream position.
pub use erf::read_erf;
/// Reads ERF-family binary data directly from bytes.
pub use erf::read_erf_from_bytes;
/// Reads ERF-family binary data directly from bytes with explicit read options.
pub use erf::read_erf_from_bytes_with_options;
/// Reads ERF-family binary data from a reader with explicit read options.
pub use erf::read_erf_with_options;
/// Reads save-archive data from a reader, accepting `MOD ` and `SAV ` input.
pub use erf::read_save_archive;
/// Reads save-archive data directly from bytes, accepting `MOD ` and `SAV ` input.
pub use erf::read_save_archive_from_bytes;
/// Writes ERF-family binary data to an output writer.
pub use erf::write_erf;
/// Serializes ERF-family binary data into a byte vector.
pub use erf::write_erf_to_vec;
/// Serializes ERF-family binary data into a byte vector with explicit options.
pub use erf::write_erf_to_vec_with_options;
/// Writes ERF-family binary data to an output writer with explicit options.
pub use erf::write_erf_with_options;
/// Writes save-archive data to an output writer using canonical `MOD ` output.
pub use erf::write_save_archive;
/// Serializes save-archive data into a byte vector using canonical `MOD ` output.
pub use erf::write_save_archive_to_vec;
/// In-memory ERF-family archive type.
pub use erf::Erf;
/// ERF-family parsing/serialization error type.
pub use erf::ErfBinaryError;
/// Supported ERF-family file signatures.
pub use erf::ErfFileType;
/// In-memory ERF localized string entry type.
pub use erf::ErfLocalizedString;
/// ERF reader behavior profile.
pub use erf::ErfReadMode;
/// ERF reader option set.
pub use erf::ErfReadOptions;
/// In-memory ERF resource entry type.
pub use erf::ErfResource;
/// ERF writer behavior profile.
pub use erf::ErfWriteMode;
/// ERF writer option set.
pub use erf::ErfWriteOptions;
/// MOD write layout policy.
pub use erf::ModLayout;
/// Reads GFF binary data from a reader at the current stream position.
pub use gff::read_gff;
/// Reads GFF binary data directly from bytes.
pub use gff::read_gff_from_bytes;
/// Writes GFF binary data to an output writer.
pub use gff::write_gff;
/// Serializes GFF binary data into a byte vector.
pub use gff::write_gff_to_vec;
/// What happened at one address of a document, from open until now.
pub use gff::Change;
/// In-memory GFF container type.
pub use gff::Gff;
/// GFF binary parsing/serialization error type.
pub use gff::GffBinaryError;
/// One open GFF file, editable by path without dropping what no view models.
pub use gff::GffDocument;
/// Failure addressing or editing a [`GffDocument`].
pub use gff::GffDocumentError;
/// In-memory GFF field type.
pub use gff::GffField;
/// In-memory localized-string payload type.
pub use gff::GffLocalizedString;
/// In-memory localized-string substring entry type.
pub use gff::GffLocalizedSubstring;
/// Address of a field or list element inside a GFF tree.
pub use gff::GffPath;
/// Failure addressing or editing a GFF tree through a path.
pub use gff::GffPathError;
/// Failure parsing a path from dot notation.
pub use gff::GffPathParseError;
/// One step of a [`GffPath`].
pub use gff::GffPathSegment;
/// In-memory GFF struct type.
pub use gff::GffStruct;
/// In-memory GFF value type.
pub use gff::GffValue;
/// Every value in a GFF tree, with the address it sits at.
pub use gff::GffWalk;
/// The magic a GFF carries when it claims no format of its own.
pub use gff::GENERIC_FILE_TYPE;
/// Packs KEY `(bif_index, resource_index)` parts into `resource_id`.
pub use key::pack_resource_id;
/// Reads KEY binary data from a reader at the current stream position.
pub use key::read_key;
/// Reads KEY binary data directly from bytes.
pub use key::read_key_from_bytes;
/// Writes KEY binary data to an output writer.
pub use key::write_key;
/// Serializes KEY binary data into a byte vector.
pub use key::write_key_to_vec;
/// In-memory KEY container type.
pub use key::Key;
/// In-memory KEY file-table entry type.
pub use key::KeyBifEntry;
/// KEY binary parsing/serialization error type.
pub use key::KeyBinaryError;
/// In-memory KEY resource entry type.
pub use key::KeyResourceEntry;
/// Reads LIP binary data from a reader at the current stream position.
pub use lip::read_lip;
/// Reads LIP binary data directly from bytes.
pub use lip::read_lip_from_bytes;
/// Writes LIP binary data to an output writer.
pub use lip::write_lip;
/// Serializes LIP binary data into a byte vector.
pub use lip::write_lip_to_vec;
/// In-memory LIP container type.
pub use lip::Lip;
/// LIP binary parsing/serialization error type.
pub use lip::LipBinaryError;
/// In-memory LIP keyframe type.
pub use lip::LipKeyframe;
/// Known LIP viseme shape IDs.
pub use lip::LipShape;
/// Lossless LIP shape code wrapper.
pub use lip::LipShapeCode;
/// Reads LTR binary data from a reader at the current stream position.
pub use ltr::read_ltr;
/// Reads LTR binary data directly from bytes.
pub use ltr::read_ltr_from_bytes;
/// Writes LTR binary data to an output writer.
pub use ltr::write_ltr;
/// Serializes LTR binary data into a byte vector.
pub use ltr::write_ltr_to_vec;
/// In-memory LTR container type.
pub use ltr::Ltr;
/// LTR binary parsing/serialization error type.
pub use ltr::LtrBinaryError;
/// In-memory LTR probability block type.
pub use ltr::LtrProbabilityBlock;
/// LTR canonical character-count constant.
pub use ltr::LTR_CHARACTER_COUNT;
/// Reads LYT ASCII data from a reader at the current stream position.
pub use lyt::read_lyt;
/// Reads LYT ASCII data directly from bytes.
pub use lyt::read_lyt_from_bytes;
/// Writes LYT ASCII data to an output writer.
pub use lyt::write_lyt;
/// Serializes LYT ASCII data into a byte vector.
pub use lyt::write_lyt_to_vec;
/// In-memory LYT container type.
pub use lyt::Lyt;
/// In-memory LYT door-hook type.
pub use lyt::LytDoorHook;
/// LYT ASCII parsing/serialization error type.
pub use lyt::LytError;
/// In-memory LYT obstacle type.
pub use lyt::LytObstacle;
/// In-memory LYT room type.
pub use lyt::LytRoom;
/// In-memory LYT track type.
pub use lyt::LytTrack;
/// Quaternion type used by LYT door-hook orientation.
pub use lyt::Quaternion;
/// Three-dimensional vector type used by LYT entries.
pub use lyt::Vec3;
/// Assign inverted counter values to all mesh nodes in DFS tree order.
pub use mdl::assign_inverted_counters;
/// Reads MDL binary data from a reader.
pub use mdl::read_mdl;
/// Reads MDL ASCII data from a buffered reader.
pub use mdl::read_mdl_ascii;
/// Reads MDL ASCII data from a string.
pub use mdl::read_mdl_ascii_from_str;
/// Reads MDL binary data from bytes.
pub use mdl::read_mdl_from_bytes;
/// Writes MDL binary data to a writer.
pub use mdl::write_mdl;
/// Writes MDL ASCII data to a writer.
pub use mdl::write_mdl_ascii;
/// Serializes MDL ASCII data into a string.
pub use mdl::write_mdl_ascii_to_string;
/// Writes MDL binary data to a byte vector.
pub use mdl::write_mdl_to_vec;
/// Writes MDL binary data with companion MDX vertex data to byte vectors.
pub use mdl::write_mdl_with_mdx_to_vec;
/// A node in the AABB binary search tree used by walkmesh collision meshes.
pub use mdl::AabbNode;
/// In-memory MDL container type.
pub use mdl::Mdl;
/// In-memory MDL AABB walkmesh node data type.
pub use mdl::MdlAabb;
/// In-memory MDL animation event type.
pub use mdl::MdlAnimEvent;
/// In-memory MDL animated mesh type.
pub use mdl::MdlAnimMesh;
/// In-memory MDL animation node type.
pub use mdl::MdlAnimNode;
/// In-memory MDL animation sequence type.
pub use mdl::MdlAnimation;
/// MDL ASCII serialization error type.
pub use mdl::MdlAsciiError;
/// In-memory MDL camera node data type.
pub use mdl::MdlCamera;
/// In-memory MDL controller type.
pub use mdl::MdlController;
/// MDL controller type enum.
pub use mdl::MdlControllerType;
/// In-memory MDL dangly mesh node data type.
pub use mdl::MdlDangly;
/// In-memory MDL emitter node data type.
pub use mdl::MdlEmitter;
/// MDL parsing error type.
pub use mdl::MdlError;
/// In-memory MDL face type (32-byte MaxFace format).
pub use mdl::MdlFace;
/// In-memory MDL keyframe type.
pub use mdl::MdlKey;
/// In-memory MDL light node data type.
pub use mdl::MdlLight;
/// In-memory MDL mesh type.
pub use mdl::MdlMesh;
/// In-memory MDL node type.
pub use mdl::MdlNode;
/// MDL node type-specific data enum.
pub use mdl::MdlNodeData;
/// In-memory MDL reference node data type.
pub use mdl::MdlReference;
/// In-memory MDL lightsaber blade mesh type.
pub use mdl::MdlSaber;
/// In-memory MDL skinned mesh type.
pub use mdl::MdlSkin;
/// Result of writing an MDL model with its companion MDX vertex data.
pub use mdl::MdlWriteResult;
/// Reads RIM binary data from a reader at the current stream position.
pub use rim::read_rim;
/// Reads RIM binary data directly from bytes.
pub use rim::read_rim_from_bytes;
/// Writes RIM binary data to an output writer.
pub use rim::write_rim;
/// Serializes RIM binary data into a byte vector.
pub use rim::write_rim_to_vec;
/// In-memory RIM archive type.
pub use rim::Rim;
/// RIM binary parsing/serialization error type.
pub use rim::RimBinaryError;
/// In-memory RIM resource entry type.
pub use rim::RimResource;
/// Map a [`GffValue`] variant to its corresponding [`GffType`].
pub use schema::gff_value_type;
/// Expected GFF field type, mirroring [`GffValue`] variants.
pub use schema::GffType;
/// Reads SSF binary data from a reader at the current stream position.
pub use ssf::read_ssf;
/// Reads SSF binary data directly from bytes.
pub use ssf::read_ssf_from_bytes;
/// Writes SSF binary data to an output writer.
pub use ssf::write_ssf;
/// Serializes SSF binary data into a byte vector.
pub use ssf::write_ssf_to_vec;
/// In-memory SSF container type.
pub use ssf::Ssf;
/// SSF binary parsing/serialization error type.
pub use ssf::SsfBinaryError;
/// SSF sound-slot identifiers.
pub use ssf::SsfSoundSlot;
/// Reads TGA data from a reader at the current stream position.
pub use tga::read_tga;
/// Reads TGA data directly from bytes.
pub use tga::read_tga_from_bytes;
/// Reads TGA data directly from bytes with explicit options.
pub use tga::read_tga_from_bytes_with_options;
/// Reads TGA data from a reader at the current stream position with explicit options.
pub use tga::read_tga_with_options;
/// Writes TGA data to an output writer.
pub use tga::write_tga;
/// Serializes TGA data into a byte vector.
pub use tga::write_tga_to_vec;
/// In-memory TGA image type.
pub use tga::Tga;
/// TGA parsing/serialization error type.
pub use tga::TgaBinaryError;
/// Source TGA bit depth metadata.
pub use tga::TgaBitsPerPixel;
/// Source TGA compression metadata.
pub use tga::TgaCompression;
/// Source TGA data-type metadata.
pub use tga::TgaDataType;
/// Source TGA header metadata.
pub use tga::TgaHeader;
/// Source TGA origin metadata.
pub use tga::TgaOrigin;
/// TGA reader input policy.
pub use tga::TgaReadMode;
/// TGA reader option set.
pub use tga::TgaReadOptions;
/// Reads TLK binary data from a reader at the current stream position.
pub use tlk::read_tlk;
/// Reads TLK binary data directly from bytes.
pub use tlk::read_tlk_from_bytes;
/// Writes TLK binary data to an output writer.
pub use tlk::write_tlk;
/// Serializes TLK binary data into a byte vector.
pub use tlk::write_tlk_to_vec;
/// In-memory TLK container type.
pub use tlk::Tlk;
/// TLK binary parsing/serialization error type.
pub use tlk::TlkBinaryError;
/// In-memory TLK entry type.
pub use tlk::TlkEntry;
/// Reads TPC binary data from a reader at the current stream position.
pub use tpc::read_tpc;
/// Reads TPC binary data directly from bytes.
pub use tpc::read_tpc_from_bytes;
/// Writes TPC binary data to an output writer.
pub use tpc::write_tpc;
/// Serializes TPC binary data into a byte vector.
pub use tpc::write_tpc_to_vec;
/// In-memory TPC container type.
pub use tpc::Tpc;
/// TPC binary parsing/serialization error type.
pub use tpc::TpcBinaryError;
/// TPC header fields.
pub use tpc::TpcHeader;
/// Header-derived TPC pixel-format classification.
pub use tpc::TpcHeaderPixelFormat;
/// Raw TPC pixel-format code.
pub use tpc::TpcPixelFormatCode;
/// Reads binary 2DA data from a reader at the current stream position.
pub use twoda::read_twoda;
/// Reads binary 2DA data directly from bytes.
pub use twoda::read_twoda_from_bytes;
/// Reads binary 2DA data directly from bytes with explicit text options.
pub use twoda::read_twoda_from_bytes_with_options;
/// Reads binary 2DA data from a reader at the current stream position with explicit text options.
pub use twoda::read_twoda_with_options;
/// Writes binary 2DA data to an output writer.
pub use twoda::write_twoda;
/// Serializes binary 2DA data into a byte vector.
pub use twoda::write_twoda_to_vec;
/// Serializes binary 2DA data into a byte vector with explicit text options.
pub use twoda::write_twoda_to_vec_with_options;
/// Writes binary 2DA data to an output writer with explicit text options.
pub use twoda::write_twoda_with_options;
/// In-memory 2DA table type.
pub use twoda::TwoDa;
/// 2DA binary parsing/serialization error type.
pub use twoda::TwoDaBinaryError;
/// Binary 2DA reader/writer text options.
pub use twoda::TwoDaBinaryOptions;
/// In-memory 2DA row type.
pub use twoda::TwoDaRow;
/// Reads TXI ASCII data from a reader at the current stream position.
pub use txi::read_txi;
/// Reads TXI ASCII data directly from bytes.
pub use txi::read_txi_from_bytes;
/// Reads TXI ASCII data directly from bytes with explicit command-token mode.
pub use txi::read_txi_from_bytes_with_options;
/// Reads TXI ASCII data from a reader with explicit command-token mode.
pub use txi::read_txi_with_options;
/// Writes TXI ASCII data to an output writer.
pub use txi::write_txi;
/// Serializes TXI ASCII data into a byte vector.
pub use txi::write_txi_to_vec;
/// Serializes TXI ASCII data into a byte vector with explicit command-token mode.
pub use txi::write_txi_to_vec_with_options;
/// Writes TXI ASCII data to an output writer with explicit command-token mode.
pub use txi::write_txi_with_options;
/// In-memory TXI container type.
pub use txi::Txi;
/// One TXI UV coordinate entry.
pub use txi::TxiCoordinate;
/// One TXI coordinate block command.
pub use txi::TxiCoordinateBlock;
/// One TXI command entry.
pub use txi::TxiDirective;
/// One TXI ordered entry.
pub use txi::TxiEntry;
/// TXI ASCII parsing/serialization error type.
pub use txi::TxiError;
/// TXI parser option set.
pub use txi::TxiReadOptions;
/// TXI writer option set.
pub use txi::TxiWriteOptions;
/// Reads VIS ASCII data from a reader at the current stream position.
pub use vis::read_vis;
/// Reads VIS ASCII data directly from bytes.
pub use vis::read_vis_from_bytes;
/// Writes VIS ASCII data to an output writer.
pub use vis::write_vis;
/// Serializes VIS ASCII data into a byte vector.
pub use vis::write_vis_to_vec;
/// In-memory VIS graph type.
pub use vis::Vis;
/// VIS ASCII parsing/serialization error type.
pub use vis::VisError;
/// Reads WAV data from a reader at the current stream position.
pub use wav::read_wav;
/// Reads WAV data directly from bytes.
pub use wav::read_wav_from_bytes;
/// Writes WAV data to an output writer using game-compatible wrapping.
pub use wav::write_wav;
/// Serializes WAV data into a byte vector using game-compatible wrapping.
pub use wav::write_wav_to_vec;
/// Serializes WAV data into a byte vector with explicit mode options.
pub use wav::write_wav_to_vec_with_options;
/// Writes WAV data to an output writer with explicit mode options.
pub use wav::write_wav_with_options;
/// In-memory WAV container type.
pub use wav::Wav;
/// WAV audio payload kind.
pub use wav::WavAudioFormat;
/// Known WAVE encoding tags.
pub use wav::WavEncoding;
/// Lossless WAVE encoding tag wrapper.
pub use wav::WavEncodingCode;
/// WAV parsing/serialization error type.
pub use wav::WavError;
/// KotOR WAV wrapper kind.
pub use wav::WavType;
/// WAVE-format metadata fields.
pub use wav::WavWaveMetadata;
/// WAV wrapper variant detected in source bytes.
pub use wav::WavWrapperKind;
/// WAV writer output mode.
pub use wav::WavWriteMode;
/// WAV writer option set.
pub use wav::WavWriteOptions;
