//! GFF V3.2 binary reader and writer.
//!
//! GFF is a typed, table-backed binary graph format used for most KotOR game
//! data objects (`UTC`, `UTI`, `ARE`, `DLG`, and others).
//!
//! ## Shape of the container
//!
//! A 56-byte header carrying an offset-and-count pair for each of six sections:
//! structs, fields, labels, the field data blob, and two index arrays. Every
//! section is located by its own header entry.
//!
//! One trap worth knowing before reading the header: the last three counts are
//! byte lengths while the first three are element counts.
//!
//! ## The overloaded word
//!
//! Both struct and field records carry a `data_or_offset` that means different
//! things by context, with no discriminator stored beside it. On a field it is
//! the value itself when the type fits in four bytes and an offset into the data
//! blob or an index array otherwise. On a struct it is a field index directly
//! when `field_count` is exactly one, and a byte offset into the field indices
//! array for any other count.
//!
//! Getting that wrong does not fail loudly, it reads a plausible number out of
//! the wrong region, which is why this module validates every range before
//! decoding rather than trusting the arithmetic.
//!
//! ## Logical Data Model
//! ```text
//! Gff
//!  `-- root GffStruct
//!       `-- [GffField(label, GffValue)]
//!            `-- nested structs/lists recursively reference tables
//! ```
//!
//! Offsets in struct and field records reference table locations or blob
//! offsets depending on field type. This module keeps those rules explicit and
//! validates all ranges before decoding.

mod coerce;
mod label;
mod omit;
mod path;
mod reader;
mod writer;

pub use coerce::*;
pub use label::*;
pub use omit::*;
pub use path::{GffPath, GffPathError, GffPathParseError, GffPathSegment};
pub use reader::{read_gff, read_gff_from_bytes};
pub use writer::{write_gff, write_gff_to_vec};

use num_enum::{IntoPrimitive, TryFromPrimitive};
use thiserror::Error;

use rakata_core::{DecodeTextError, EncodeTextError, ResRef, StrRef, TextEncoding};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// GFF V3.2 header size.
const GFF_HEADER_SIZE: usize = 56;
/// Size of one struct-table entry.
const STRUCT_ENTRY_SIZE: usize = 12;
/// Size of one field-table entry.
const FIELD_ENTRY_SIZE: usize = 12;
/// Fixed width for field labels in the label table.
const LABEL_SIZE: usize = 16;
/// Binary GFF version supported by KotOR.
const GFF_VERSION_V32: [u8; 4] = *b"V3.2";
/// Default encoding used for non-localized GFF text values.
const DEFAULT_TEXT_ENCODING: TextEncoding = TextEncoding::Windows1252;

/// In-memory representation of a binary GFF file.
#[derive(Debug, Clone, PartialEq)]
pub struct Gff {
    /// Four-byte file type (`GFF `, `UTC `, `UTI `, ...).
    pub file_type: [u8; 4],
    /// Root structure.
    pub root: GffStruct,
}

impl Gff {
    /// Creates a GFF value with the provided file type and root structure.
    pub fn new(file_type: [u8; 4], root: GffStruct) -> Self {
        Self { file_type, root }
    }

    /// Creates a generic `GFF ` container.
    pub fn generic(root: GffStruct) -> Self {
        Self {
            file_type: *b"GFF ",
            root,
        }
    }
}

impl DecodeBinary for Gff {
    type Error = GffBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_gff_from_bytes(bytes)
    }
}

impl EncodeBinary for Gff {
    type Error = GffBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_gff_to_vec(self)
    }
}

/// One GFF struct node.
#[derive(Debug, Clone, PartialEq)]
pub struct GffStruct {
    /// Struct ID from the binary table.
    pub struct_id: i32,
    /// Ordered fields for this struct.
    pub fields: Vec<GffField>,
}

impl GffStruct {
    /// Creates an empty struct with the given `struct_id`.
    pub fn new(struct_id: i32) -> Self {
        Self {
            struct_id,
            fields: Vec::new(),
        }
    }

    /// Creates a struct with pre-populated fields.
    pub fn with_fields(struct_id: i32, fields: Vec<GffField>) -> Self {
        Self { struct_id, fields }
    }

    /// Appends a new field.
    pub fn push_field(&mut self, label: impl TryInto<GffLabel>, value: GffValue) {
        self.fields.push(GffField {
            label: label
                .try_into()
                .unwrap_or_else(|_| panic!("failed to push field with invalid label")),
            value,
        });
    }

    /// Returns the first field value that matches `label`.
    pub fn field(&self, label: &str) -> Option<&GffValue> {
        self.fields
            .iter()
            .find(|field| field.label == label)
            .map(|field| &field.value)
    }
}

/// One labeled GFF field.
#[derive(Debug, Clone, PartialEq)]
pub struct GffField {
    /// Field label.
    pub label: GffLabel,
    /// Field payload.
    pub value: GffValue,
}

/// Runtime value for one GFF field.
#[derive(Debug, Clone, PartialEq)]
pub enum GffValue {
    /// Unsigned 8-bit integer.
    UInt8(u8),
    /// Signed 8-bit integer.
    Int8(i8),
    /// Unsigned 16-bit integer.
    UInt16(u16),
    /// Signed 16-bit integer.
    Int16(i16),
    /// Unsigned 32-bit integer.
    UInt32(u32),
    /// Signed 32-bit integer.
    Int32(i32),
    /// Unsigned 64-bit integer.
    UInt64(u64),
    /// Signed 64-bit integer.
    Int64(i64),
    /// 32-bit floating point.
    Single(f32),
    /// 64-bit floating point.
    Double(f64),
    /// CExoString.
    String(String),
    /// CResRef canonicalized to the typed resource reference.
    ResRef(ResRef),
    /// CExoLocString payload.
    LocalizedString(GffLocalizedString),
    /// Arbitrary binary blob.
    Binary(Vec<u8>),
    /// Nested struct.
    Struct(Box<GffStruct>),
    /// Struct list.
    List(Vec<GffStruct>),
    /// Vector4 / orientation.
    Vector4([f32; 4]),
    /// Vector3 / position.
    Vector3([f32; 3]),
    /// StrRef extension field (type id 18).
    StrRef(StrRef),
}

impl GffValue {
    /// Test/fixture helper: constructs a [`GffValue::ResRef`] from a string
    /// literal, panicking on invalid input.
    ///
    /// Production code should construct `GffValue::ResRef(resref)` directly
    /// with a validated [`ResRef`]. This helper exists so fixture generators
    /// and unit tests can avoid boilerplate when the input is a known-valid
    /// literal.
    #[doc(hidden)]
    pub fn resref_lit(value: &str) -> Self {
        GffValue::ResRef(ResRef::new(value).expect("valid resref literal"))
    }
}

/// CExoLocString payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GffLocalizedString {
    /// TLK string reference (`StrRef::invalid()` means use substrings).
    pub string_ref: StrRef,
    /// Embedded localized substrings.
    pub substrings: Vec<GffLocalizedSubstring>,
}

impl Default for GffLocalizedString {
    /// An empty localized string: no TLK reference and no substrings.
    ///
    /// `StrRef::invalid()` is the engine's own "no TLK entry" marker rather
    /// than a stand-in, so this is the genuine empty value for the type.
    fn default() -> Self {
        Self::new(StrRef::invalid())
    }
}

impl GffLocalizedString {
    /// Creates an empty localized string.
    pub fn new(string_ref: impl Into<StrRef>) -> Self {
        Self {
            string_ref: string_ref.into(),
            substrings: Vec::new(),
        }
    }
}

/// One localized substring entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GffLocalizedSubstring {
    /// Packed string ID (`language_id * 2 + gender`).
    pub string_id: u32,
    /// Decoded text payload.
    pub text: String,
}

impl GffLocalizedSubstring {
    /// Returns the language ID portion (`string_id / 2`).
    pub fn language_id(&self) -> u32 {
        self.string_id / 2
    }

    /// Returns `true` for feminine entries (`string_id % 2 == 1`).
    pub fn is_feminine(&self) -> bool {
        self.string_id % 2 == 1
    }
}

/// Errors produced while parsing or writing binary GFF data.
#[derive(Debug, Error)]
pub enum GffBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header/body layout is invalid or truncated.
    #[error("invalid GFF header: {0}")]
    InvalidHeader(String),
    /// GFF version is unsupported.
    #[error("invalid GFF version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Encountered an unknown field type ID.
    #[error("invalid GFF field type id: {0}")]
    InvalidFieldType(u32),
    /// In-memory data is not valid for binary serialization.
    #[error("invalid GFF data: {0}")]
    InvalidData(String),
    /// Value cannot fit the target on-disk width.
    #[error("value overflow while writing `{0}`")]
    ValueOverflow(&'static str),
    /// Label exceeds 16 bytes after encoding.
    #[error("label `{label}` encoded length {len} exceeds maximum {max}")]
    LabelTooLong {
        /// Label text.
        label: String,
        /// Encoded byte length.
        len: usize,
        /// Maximum allowed byte length.
        max: usize,
    },
    /// Text cannot be represented in the target encoding.
    #[error("GFF text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Context path for error reporting.
        context: String,
        /// Source encoding error.
        #[source]
        source: EncodeTextError,
    },
    /// Text bytes cannot be decoded losslessly.
    #[error("GFF text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Context path for error reporting.
        context: String,
        /// Source decoding error.
        #[source]
        source: DecodeTextError,
    },
    /// Language ID maps to an unsupported encoding.
    #[error("unsupported language id {0} for localized string encoding")]
    UnsupportedLanguageEncoding(u32),
}

impl From<binary::BinaryLayoutError> for GffBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, IntoPrimitive, TryFromPrimitive)]
#[repr(u32)]
pub(super) enum FieldType {
    UInt8 = 0,
    Int8 = 1,
    UInt16 = 2,
    Int16 = 3,
    UInt32 = 4,
    Int32 = 5,
    UInt64 = 6,
    Int64 = 7,
    Single = 8,
    Double = 9,
    String = 10,
    ResRef = 11,
    LocalizedString = 12,
    Binary = 13,
    Struct = 14,
    List = 15,
    Vector4 = 16,
    Vector3 = 17,
    StrRef = 18,
}

pub(super) fn to_u32(value: usize, name: &'static str) -> Result<u32, GffBinaryError> {
    u32::try_from(value).map_err(|_| GffBinaryError::ValueOverflow(name))
}

pub(super) fn to_usize(value: u32, name: &'static str) -> Result<usize, GffBinaryError> {
    binary::checked_to_usize(value, name).map_err(|_| {
        GffBinaryError::InvalidData(format!("{name} does not fit target platform usize"))
    })
}

//
// Serde Support (JSON)
//

#[cfg(feature = "serde")]
/// JSON serialization support for GFF.
pub mod serde_json_fmt {
    use super::*;
    use serde::{Deserialize, Serialize};
    use serde_json::{from_slice, from_str, to_string_pretty, to_vec};
    use std::collections::BTreeMap;

    /// Serializes a GFF to JSON.
    pub fn write_gff_to_json(gff: &Gff) -> Result<String, GffBinaryError> {
        let dto = GffDto::from(gff);
        to_string_pretty(&dto).map_err(|e| GffBinaryError::InvalidData(e.to_string()))
    }

    /// Serializes a GFF to JSON bytes.
    pub fn write_gff_to_json_vec(gff: &Gff) -> Result<Vec<u8>, GffBinaryError> {
        let dto = GffDto::from(gff);
        to_vec(&dto).map_err(|e| GffBinaryError::InvalidData(e.to_string()))
    }

    /// Deserializes a GFF from JSON.
    pub fn read_gff_from_json(json: &str) -> Result<Gff, GffBinaryError> {
        let dto: GffDto = from_str(json).map_err(|e| GffBinaryError::InvalidData(e.to_string()))?;
        Gff::try_from(dto)
    }

    /// Deserializes a GFF from JSON bytes.
    pub fn read_gff_from_json_bytes(bytes: &[u8]) -> Result<Gff, GffBinaryError> {
        let dto: GffDto =
            from_slice(bytes).map_err(|e| GffBinaryError::InvalidData(e.to_string()))?;
        Gff::try_from(dto)
    }

    /// Serializable DTO for the root GFF file.
    #[derive(Serialize, Deserialize)]
    pub struct GffDto {
        /// File type signature (e.g. "UTC ").
        pub file_type: String,
        /// Root struct data.
        pub root: GffStructDto,
    }

    /// Serializable DTO for a GFF struct.
    #[derive(Serialize, Deserialize)]
    pub struct GffStructDto {
        /// Struct ID (usually -1 for root, or specific ID for list items).
        pub struct_id: i32,
        /// Field map (sorted by label).
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        pub fields: BTreeMap<String, GffValueDto>,
    }

    /// Serializable DTO for a GFF field value.
    #[derive(Serialize, Deserialize)]
    #[serde(tag = "type", content = "value")]
    pub enum GffValueDto {
        /// Unsigned 8-bit integer.
        UInt8(u8),
        /// Signed 8-bit integer.
        Int8(i8),
        /// Unsigned 16-bit integer.
        UInt16(u16),
        /// Signed 16-bit integer.
        Int16(i16),
        /// Unsigned 32-bit integer.
        UInt32(u32),
        /// Signed 32-bit integer.
        Int32(i32),
        /// Unsigned 64-bit integer.
        UInt64(u64),
        /// Signed 64-bit integer.
        Int64(i64),
        /// 32-bit float.
        Single(f32),
        /// 64-bit float.
        Double(f64),
        /// String value.
        String(String),
        /// Resource reference string.
        ResRef(String),
        /// Localized string object.
        LocalizedString(GffLocalizedStringDto),
        /// Binary blob (serialized as hex string).
        #[serde(with = "hex_bytes")]
        Binary(Vec<u8>),
        /// Nested struct.
        Struct(Box<GffStructDto>),
        /// List of structs.
        List(Vec<GffStructDto>),
        /// 4-component vector.
        Vector4([f32; 4]),
        /// 3-component vector.
        Vector3([f32; 3]),
        /// String reference ID.
        StrRef(i32),
    }

    /// Serializable DTO for a localized string.
    #[derive(Serialize, Deserialize)]
    pub struct GffLocalizedStringDto {
        /// Reference into `dialog.tlk`.
        pub str_ref: i32,
        /// Map of language ID to localized text.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        pub substrings: BTreeMap<u32, String>,
    }

    impl From<&Gff> for GffDto {
        fn from(gff: &Gff) -> Self {
            let file_type = rakata_core::text::decode_text(
                &gff.file_type,
                rakata_core::text::TextEncoding::Windows1252,
            );
            Self {
                file_type,
                root: GffStructDto::from(&gff.root),
            }
        }
    }

    impl TryFrom<GffDto> for Gff {
        type Error = GffBinaryError;

        fn try_from(dto: GffDto) -> Result<Self, Self::Error> {
            let mut file_type = [0u8; 4];
            let bytes = dto.file_type.as_bytes();
            if bytes.len() > 4 {
                return Err(GffBinaryError::InvalidHeader("file_type too long".into()));
            }
            file_type[..bytes.len()].copy_from_slice(bytes);

            Ok(Self {
                file_type,
                root: GffStruct::try_from(dto.root)?,
            })
        }
    }

    impl From<&GffStruct> for GffStructDto {
        fn from(s: &GffStruct) -> Self {
            let mut fields = BTreeMap::new();
            for field in &s.fields {
                fields.insert(field.label.to_string(), GffValueDto::from(&field.value));
            }
            Self {
                struct_id: s.struct_id,
                fields,
            }
        }
    }

    impl TryFrom<GffStructDto> for GffStruct {
        type Error = GffBinaryError;

        fn try_from(dto: GffStructDto) -> Result<Self, Self::Error> {
            let mut fields = Vec::with_capacity(dto.fields.len());
            for (label, value_dto) in dto.fields {
                fields.push(GffField {
                    label: label.try_into().map_err(|_| {
                        GffBinaryError::InvalidData("Invalid GFF label in JSON".into())
                    })?,
                    value: GffValue::try_from(value_dto)?,
                });
            }
            Ok(Self {
                struct_id: dto.struct_id,
                fields,
            })
        }
    }

    impl From<&GffValue> for GffValueDto {
        fn from(v: &GffValue) -> Self {
            match v {
                GffValue::UInt8(x) => Self::UInt8(*x),
                GffValue::Int8(x) => Self::Int8(*x),
                GffValue::UInt16(x) => Self::UInt16(*x),
                GffValue::Int16(x) => Self::Int16(*x),
                GffValue::UInt32(x) => Self::UInt32(*x),
                GffValue::Int32(x) => Self::Int32(*x),
                GffValue::UInt64(x) => Self::UInt64(*x),
                GffValue::Int64(x) => Self::Int64(*x),
                GffValue::Single(x) => Self::Single(*x),
                GffValue::Double(x) => Self::Double(*x),
                GffValue::String(x) => Self::String(x.clone()),
                GffValue::ResRef(x) => Self::ResRef(x.to_string()),
                GffValue::LocalizedString(x) => {
                    Self::LocalizedString(GffLocalizedStringDto::from(x))
                }
                GffValue::Binary(x) => Self::Binary(x.clone()),
                GffValue::Struct(x) => Self::Struct(Box::new(GffStructDto::from(x.as_ref()))),
                GffValue::List(x) => Self::List(x.iter().map(GffStructDto::from).collect()),
                GffValue::Vector4(x) => Self::Vector4(*x),
                GffValue::Vector3(x) => Self::Vector3(*x),
                GffValue::StrRef(x) => Self::StrRef(x.raw()),
            }
        }
    }

    impl TryFrom<GffValueDto> for GffValue {
        type Error = GffBinaryError;

        fn try_from(dto: GffValueDto) -> Result<Self, Self::Error> {
            Ok(match dto {
                GffValueDto::UInt8(x) => Self::UInt8(x),
                GffValueDto::Int8(x) => Self::Int8(x),
                GffValueDto::UInt16(x) => Self::UInt16(x),
                GffValueDto::Int16(x) => Self::Int16(x),
                GffValueDto::UInt32(x) => Self::UInt32(x),
                GffValueDto::Int32(x) => Self::Int32(x),
                GffValueDto::UInt64(x) => Self::UInt64(x),
                GffValueDto::Int64(x) => Self::Int64(x),
                GffValueDto::Single(x) => Self::Single(x),
                GffValueDto::Double(x) => Self::Double(x),
                GffValueDto::String(x) => Self::String(x),
                GffValueDto::ResRef(x) => Self::ResRef(
                    ResRef::new(&x)
                        .map_err(|e| GffBinaryError::InvalidData(format!("resref `{x}`: {e}")))?,
                ),
                GffValueDto::LocalizedString(x) => {
                    Self::LocalizedString(GffLocalizedString::from(x))
                }
                GffValueDto::Binary(x) => Self::Binary(x),
                GffValueDto::Struct(x) => Self::Struct(Box::new(GffStruct::try_from(*x)?)),
                GffValueDto::List(x) => {
                    let mut list = Vec::with_capacity(x.len());
                    for item in x {
                        list.push(GffStruct::try_from(item)?);
                    }
                    Self::List(list)
                }
                GffValueDto::Vector4(x) => Self::Vector4(x),
                GffValueDto::Vector3(x) => Self::Vector3(x),
                GffValueDto::StrRef(x) => Self::StrRef(StrRef::from_raw(x)),
            })
        }
    }

    impl From<&GffLocalizedString> for GffLocalizedStringDto {
        fn from(s: &GffLocalizedString) -> Self {
            let mut substrings = BTreeMap::new();
            for sub in &s.substrings {
                substrings.insert(sub.string_id, sub.text.clone());
            }
            Self {
                str_ref: s.string_ref.raw(),
                substrings,
            }
        }
    }

    impl From<GffLocalizedStringDto> for GffLocalizedString {
        fn from(dto: GffLocalizedStringDto) -> Self {
            let mut substrings = Vec::with_capacity(dto.substrings.len());
            for (string_id, text) in dto.substrings {
                substrings.push(GffLocalizedSubstring { string_id, text });
            }
            Self {
                string_ref: StrRef::from_raw(dto.str_ref),
                substrings,
            }
        }
    }

    mod hex_bytes {
        use serde::{Deserialize, Deserializer, Serializer};

        pub fn serialize<S>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            let hex = hex_encode(bytes);
            serializer.serialize_str(&hex)
        }

        pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
        where
            D: Deserializer<'de>,
        {
            let s = String::deserialize(deserializer)?;
            hex_decode(&s).map_err(serde::de::Error::custom)
        }

        fn hex_encode(bytes: &[u8]) -> String {
            use std::fmt::Write;
            let mut s = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                write!(&mut s, "{b:02X}").expect("writing to a String cannot fail");
            }
            s
        }

        fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
            if !s.len().is_multiple_of(2) {
                return Err("odd length hex string".into());
            }
            let mut bytes = Vec::with_capacity(s.len() / 2);
            for i in (0..s.len()).step_by(2) {
                let byte_str = &s[i..i + 2];
                let byte = u8::from_str_radix(byte_str, 16)
                    .map_err(|e| format!("invalid hex byte {}: {}", byte_str, e))?;
                bytes.push(byte);
            }
            Ok(bytes)
        }
    }
}

#[cfg(feature = "serde")]
pub use serde_json_fmt::{
    read_gff_from_json, read_gff_from_json_bytes, write_gff_to_json, write_gff_to_json_vec,
};

#[cfg(test)]
mod tests {
    use super::GffLocalizedString;
    use rakata_core::StrRef;

    #[test]
    fn a_default_localized_string_is_empty_and_unreferenced() {
        let value = GffLocalizedString::default();

        assert_eq!(value.string_ref, StrRef::invalid());
        assert!(value.substrings.is_empty());
        assert_eq!(value, GffLocalizedString::new(StrRef::invalid()));
    }
}
