//! GFF V3.2 binary reader and writer.
//!
//! GFF is a typed, table-backed binary graph format used for most KotOR game
//! data objects (`UTC`, `UTI`, `ARE`, `DLG`, and others).
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (56 bytes)            |
//! | file_type + version +        |
//! | offsets/counts for tables    |
//! +------------------------------+ struct_offset
//! | Struct table                 |
//! | 12 bytes * struct_count      |
//! +------------------------------+ field_offset
//! | Field table                  |
//! | 12 bytes * field_count       |
//! +------------------------------+ label_offset
//! | Label table                  |
//! | 16 bytes * label_count       |
//! +------------------------------+ field_data_offset
//! | Field data blob              |
//! +------------------------------+ field_indices_offset
//! | Field indices array (u32)    |
//! +------------------------------+ list_indices_offset
//! | List indices array (u32)     |
//! +------------------------------+
//! ```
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

use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use thiserror::Error;

use rakata_core::{
    decode_text_strict, encode_text, text_encoding_for_language, DecodeTextError, EncodeTextError,
    StrRef, TextEncoding,
};

use crate::binary::{self, write_u32, DecodeBinary, EncodeBinary};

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
    pub fn push_field(&mut self, label: impl Into<String>, value: GffValue) {
        self.fields.push(GffField {
            label: label.into(),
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
    pub label: String,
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
    /// CResRef as raw text.
    ResRef(String),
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

/// CExoLocString payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GffLocalizedString {
    /// TLK string reference (`StrRef::invalid()` means use substrings).
    pub string_ref: StrRef,
    /// Embedded localized substrings.
    pub substrings: Vec<GffLocalizedSubstring>,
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

/// Reads a binary GFF file from a reader.
///
/// The stream is consumed from its current position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_gff<R: Read>(reader: &mut R) -> Result<Gff, GffBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    crate::trace_debug!(bytes_len = bytes.len(), "read gff bytes from reader");
    read_gff_from_bytes(&bytes)
}

/// Reads a binary GFF file from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_gff_from_bytes(bytes: &[u8]) -> Result<Gff, GffBinaryError> {
    let header = parse_header(bytes)?;
    let labels = read_labels(bytes, &header)?;
    let parser = GffParser {
        bytes,
        header,
        labels,
    };
    let root = parser.read_struct(0, 0)?;
    crate::trace_debug!(
        file_type = ?parser.header.file_type,
        struct_count = parser.header.struct_count,
        field_count = parser.header.field_count,
        label_count = parser.header.label_count,
        root_field_count = root.fields.len(),
        "parsed gff from bytes"
    );
    Ok(Gff {
        file_type: parser.header.file_type,
        root,
    })
}

/// Writes a GFF in binary V3.2 format.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, gff), fields(file_type = ?gff.file_type))
)]
pub fn write_gff<W: Write>(writer: &mut W, gff: &Gff) -> Result<(), GffBinaryError> {
    let mut state = GffWriterState::default();
    let root_index = state.build_struct(&gff.root)?;
    if root_index != 0 {
        return Err(GffBinaryError::InvalidData(
            "internal writer error: root struct index is not zero".into(),
        ));
    }

    let struct_offset = GFF_HEADER_SIZE;
    let struct_table_size = state
        .structs
        .len()
        .checked_mul(STRUCT_ENTRY_SIZE)
        .ok_or(GffBinaryError::ValueOverflow("struct_table_size"))?;
    let field_offset = struct_offset
        .checked_add(struct_table_size)
        .ok_or(GffBinaryError::ValueOverflow("field_offset"))?;
    let field_table_size = state
        .fields
        .len()
        .checked_mul(FIELD_ENTRY_SIZE)
        .ok_or(GffBinaryError::ValueOverflow("field_table_size"))?;
    let label_offset = field_offset
        .checked_add(field_table_size)
        .ok_or(GffBinaryError::ValueOverflow("label_offset"))?;
    let labels_size = state
        .labels
        .len()
        .checked_mul(LABEL_SIZE)
        .ok_or(GffBinaryError::ValueOverflow("labels_size"))?;
    let field_data_offset = label_offset
        .checked_add(labels_size)
        .ok_or(GffBinaryError::ValueOverflow("field_data_offset"))?;
    let field_indices_offset = field_data_offset
        .checked_add(state.field_data.len())
        .ok_or(GffBinaryError::ValueOverflow("field_indices_offset"))?;
    let list_indices_offset = field_indices_offset
        .checked_add(state.field_indices.len())
        .ok_or(GffBinaryError::ValueOverflow("list_indices_offset"))?;

    writer.write_all(&gff.file_type)?;
    writer.write_all(&GFF_VERSION_V32)?;
    write_u32(writer, to_u32(struct_offset, "struct_offset")?)?;
    write_u32(writer, to_u32(state.structs.len(), "struct_count")?)?;
    write_u32(writer, to_u32(field_offset, "field_offset")?)?;
    write_u32(writer, to_u32(state.fields.len(), "field_count")?)?;
    write_u32(writer, to_u32(label_offset, "label_offset")?)?;
    write_u32(writer, to_u32(state.labels.len(), "label_count")?)?;
    write_u32(writer, to_u32(field_data_offset, "field_data_offset")?)?;
    write_u32(writer, to_u32(state.field_data.len(), "field_data_count")?)?;
    write_u32(
        writer,
        to_u32(field_indices_offset, "field_indices_offset")?,
    )?;
    write_u32(
        writer,
        to_u32(state.field_indices.len(), "field_indices_count")?,
    )?;
    write_u32(writer, to_u32(list_indices_offset, "list_indices_offset")?)?;
    write_u32(
        writer,
        to_u32(state.list_indices.len(), "list_indices_count")?,
    )?;

    for entry in &state.structs {
        write_u32(writer, u32::from_le_bytes(entry.struct_id.to_le_bytes()))?;
        write_u32(writer, entry.data_or_offset)?;
        write_u32(writer, entry.field_count)?;
    }
    for entry in &state.fields {
        write_u32(writer, entry.field_type)?;
        write_u32(writer, entry.label_index)?;
        write_u32(writer, entry.data_or_offset)?;
    }
    for label in &state.labels {
        let encoded =
            encode_with_context(label, format!("label `{label}`"), DEFAULT_TEXT_ENCODING)?;
        if encoded.len() > LABEL_SIZE {
            return Err(GffBinaryError::LabelTooLong {
                label: label.clone(),
                len: encoded.len(),
                max: LABEL_SIZE,
            });
        }
        let mut field = [0_u8; LABEL_SIZE];
        field[..encoded.len()].copy_from_slice(&encoded);
        writer.write_all(&field)?;
    }
    writer.write_all(&state.field_data)?;
    writer.write_all(&state.field_indices)?;
    writer.write_all(&state.list_indices)?;
    crate::trace_debug!(
        struct_count = state.structs.len(),
        field_count = state.fields.len(),
        label_count = state.labels.len(),
        field_data_len = state.field_data.len(),
        field_indices_len = state.field_indices.len(),
        list_indices_len = state.list_indices.len(),
        "wrote gff tables to writer"
    );
    Ok(())
}

/// Serializes a GFF to a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(gff)))]
pub fn write_gff_to_vec(gff: &Gff) -> Result<Vec<u8>, GffBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_gff(&mut cursor, gff)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized gff to vec");
    Ok(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, IntoPrimitive, TryFromPrimitive)]
#[repr(u32)]
enum FieldType {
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

#[derive(Debug, Clone, Copy)]
struct GffHeader {
    file_type: [u8; 4],
    struct_offset: usize,
    struct_count: usize,
    field_offset: usize,
    field_count: usize,
    label_offset: usize,
    label_count: usize,
    field_data_offset: usize,
    field_data_count: usize,
    field_indices_offset: usize,
    field_indices_count: usize,
    list_indices_offset: usize,
    list_indices_count: usize,
}

struct GffParser<'a> {
    bytes: &'a [u8],
    header: GffHeader,
    labels: Vec<String>,
}

impl<'a> GffParser<'a> {
    fn read_struct(&self, struct_index: usize, depth: usize) -> Result<GffStruct, GffBinaryError> {
        if depth > self.header.struct_count {
            return Err(GffBinaryError::InvalidData(
                "detected nested struct cycle while reading".into(),
            ));
        }
        if struct_index >= self.header.struct_count {
            return Err(GffBinaryError::InvalidData(format!(
                "struct index {struct_index} out of range"
            )));
        }

        let base = self
            .header
            .struct_offset
            .checked_add(
                struct_index
                    .checked_mul(STRUCT_ENTRY_SIZE)
                    .ok_or_else(|| GffBinaryError::InvalidHeader("struct index overflow".into()))?,
            )
            .ok_or_else(|| GffBinaryError::InvalidHeader("struct base overflow".into()))?;
        let struct_id = read_i32(self.bytes, base)?;
        let data_or_offset = binary::read_u32(self.bytes, base + 4)?;
        let field_count = usize::try_from(binary::read_u32(self.bytes, base + 8)?)
            .map_err(|_| GffBinaryError::InvalidData("field count does not fit usize".into()))?;

        let mut fields = Vec::with_capacity(field_count);
        match field_count {
            0 => {}
            1 => {
                let field_index = usize::try_from(data_or_offset).map_err(|_| {
                    GffBinaryError::InvalidData("single field index does not fit usize".into())
                })?;
                fields.push(self.read_field(field_index, depth + 1)?);
            }
            _ => {
                let indices_rel_offset = usize::try_from(data_or_offset).map_err(|_| {
                    GffBinaryError::InvalidData("field indices offset does not fit usize".into())
                })?;
                let indices_size = field_count.checked_mul(4).ok_or_else(|| {
                    GffBinaryError::InvalidData("field indices size overflow".into())
                })?;
                if indices_rel_offset
                    .checked_add(indices_size)
                    .is_none_or(|end| end > self.header.field_indices_count)
                {
                    return Err(GffBinaryError::InvalidData(format!(
                        "field indices block out of range for struct {struct_index}"
                    )));
                }
                let indices_base = self
                    .header
                    .field_indices_offset
                    .checked_add(indices_rel_offset)
                    .ok_or_else(|| {
                        GffBinaryError::InvalidData("field indices absolute offset overflow".into())
                    })?;
                for i in 0..field_count {
                    let field_index =
                        usize::try_from(binary::read_u32(self.bytes, indices_base + i * 4)?)
                            .map_err(|_| {
                                GffBinaryError::InvalidData(
                                    "field index from field-indices table does not fit usize"
                                        .into(),
                                )
                            })?;
                    fields.push(self.read_field(field_index, depth + 1)?);
                }
            }
        }

        Ok(GffStruct { struct_id, fields })
    }

    fn read_field(&self, field_index: usize, depth: usize) -> Result<GffField, GffBinaryError> {
        if field_index >= self.header.field_count {
            return Err(GffBinaryError::InvalidData(format!(
                "field index {field_index} out of range"
            )));
        }
        let base = self
            .header
            .field_offset
            .checked_add(
                field_index
                    .checked_mul(FIELD_ENTRY_SIZE)
                    .ok_or_else(|| GffBinaryError::InvalidHeader("field index overflow".into()))?,
            )
            .ok_or_else(|| GffBinaryError::InvalidHeader("field base overflow".into()))?;

        let field_type_raw = binary::read_u32(self.bytes, base)?;
        let field_type = FieldType::try_from(field_type_raw)
            .map_err(|_| GffBinaryError::InvalidFieldType(field_type_raw))?;
        let label_index = usize::try_from(binary::read_u32(self.bytes, base + 4)?)
            .map_err(|_| GffBinaryError::InvalidData("label index does not fit usize".into()))?;
        let data_or_offset = binary::read_u32(self.bytes, base + 8)?;
        let label = self
            .labels
            .get(label_index)
            .ok_or_else(|| {
                GffBinaryError::InvalidData(format!("label index {label_index} out of range"))
            })?
            .clone();

        let value = match field_type {
            FieldType::UInt8 => GffValue::UInt8((data_or_offset & 0xFF) as u8),
            FieldType::Int8 => GffValue::Int8(i8::from_le_bytes([(data_or_offset & 0xFF) as u8])),
            FieldType::UInt16 => GffValue::UInt16((data_or_offset & 0xFFFF) as u16),
            FieldType::Int16 => GffValue::Int16(i16::from_le_bytes(
                ((data_or_offset & 0xFFFF) as u16).to_le_bytes(),
            )),
            FieldType::UInt32 => GffValue::UInt32(data_or_offset),
            FieldType::Int32 => GffValue::Int32(i32::from_le_bytes(data_or_offset.to_le_bytes())),
            FieldType::Single => GffValue::Single(f32::from_bits(data_or_offset)),
            FieldType::UInt64 => GffValue::UInt64(read_u64_at_field_data(self, data_or_offset)?),
            FieldType::Int64 => GffValue::Int64(i64::from_le_bytes(
                read_u64_at_field_data(self, data_or_offset)?.to_le_bytes(),
            )),
            FieldType::Double => GffValue::Double(f64::from_bits(read_u64_at_field_data(
                self,
                data_or_offset,
            )?)),
            FieldType::String => GffValue::String(read_sized_string(
                self,
                data_or_offset,
                format!("field[{field_index}] string"),
            )?),
            FieldType::ResRef => GffValue::ResRef(read_sized_string_u8(
                self,
                data_or_offset,
                format!("field[{field_index}] resref"),
            )?),
            FieldType::LocalizedString => {
                GffValue::LocalizedString(read_localized_string(self, data_or_offset, field_index)?)
            }
            FieldType::Binary => GffValue::Binary(read_binary_blob(self, data_or_offset)?),
            FieldType::Struct => {
                let struct_index = usize::try_from(data_or_offset).map_err(|_| {
                    GffBinaryError::InvalidData("nested struct index does not fit usize".into())
                })?;
                GffValue::Struct(Box::new(self.read_struct(struct_index, depth + 1)?))
            }
            FieldType::List => GffValue::List(read_struct_list(self, data_or_offset, depth + 1)?),
            FieldType::Vector4 => GffValue::Vector4(read_vector4(self, data_or_offset)?),
            FieldType::Vector3 => GffValue::Vector3(read_vector3(self, data_or_offset)?),
            FieldType::StrRef => GffValue::StrRef(StrRef::from_raw(i32::from_le_bytes(
                data_or_offset.to_le_bytes(),
            ))),
        };

        Ok(GffField { label, value })
    }
}

#[derive(Debug, Clone, Copy)]
struct TempStructEntry {
    struct_id: i32,
    data_or_offset: u32,
    field_count: u32,
}

#[derive(Debug, Clone, Copy)]
struct TempFieldEntry {
    field_type: u32,
    label_index: u32,
    data_or_offset: u32,
}

#[derive(Default)]
struct GffWriterState {
    labels: Vec<String>,
    label_indices: HashMap<String, u32>,
    structs: Vec<TempStructEntry>,
    fields: Vec<TempFieldEntry>,
    field_data: Vec<u8>,
    field_indices: Vec<u8>,
    list_indices: Vec<u8>,
}

impl GffWriterState {
    fn build_struct(&mut self, structure: &GffStruct) -> Result<u32, GffBinaryError> {
        let struct_index = self.structs.len();
        let struct_index_u32 = to_u32(struct_index, "struct_index")?;
        self.structs.push(TempStructEntry {
            struct_id: structure.struct_id,
            data_or_offset: u32::MAX,
            field_count: 0,
        });

        let mut field_indices = Vec::with_capacity(structure.fields.len());
        for field in &structure.fields {
            field_indices.push(self.build_field(field)?);
        }

        let (data_or_offset, field_count) = match field_indices.len() {
            0 => (u32::MAX, 0),
            1 => (field_indices[0], 1),
            _ => {
                let offset = to_u32(self.field_indices.len(), "field_indices_offset")?;
                for field_index in &field_indices {
                    push_u32(&mut self.field_indices, *field_index);
                }
                (offset, to_u32(field_indices.len(), "field_count")?)
            }
        };
        self.structs[struct_index] = TempStructEntry {
            struct_id: structure.struct_id,
            data_or_offset,
            field_count,
        };
        Ok(struct_index_u32)
    }

    fn build_field(&mut self, field: &GffField) -> Result<u32, GffBinaryError> {
        if field.label.contains('\0') {
            return Err(GffBinaryError::InvalidData(format!(
                "field label `{}` contains NUL byte",
                field.label
            )));
        }
        let field_index = self.fields.len();
        let field_index_u32 = to_u32(field_index, "field_index")?;
        let label_index = self.label_index(&field.label)?;
        // Reserve the field slot before recursive payload building so parent
        // field indices remain stable when nested structs/lists emit more
        // fields during recursion.
        self.fields.push(TempFieldEntry {
            field_type: 0,
            label_index,
            data_or_offset: 0,
        });
        let (field_type, data_or_offset) = self.build_field_payload(&field.value)?;
        self.fields[field_index] = TempFieldEntry {
            field_type: u32::from(field_type),
            label_index,
            data_or_offset,
        };
        Ok(field_index_u32)
    }

    fn build_field_payload(
        &mut self,
        value: &GffValue,
    ) -> Result<(FieldType, u32), GffBinaryError> {
        let payload = match value {
            GffValue::UInt8(v) => (FieldType::UInt8, u32::from(*v)),
            GffValue::Int8(v) => (
                FieldType::Int8,
                u32::from_le_bytes(i32::from(*v).to_le_bytes()),
            ),
            GffValue::UInt16(v) => (FieldType::UInt16, u32::from(*v)),
            GffValue::Int16(v) => (
                FieldType::Int16,
                u32::from_le_bytes(i32::from(*v).to_le_bytes()),
            ),
            GffValue::UInt32(v) => (FieldType::UInt32, *v),
            GffValue::Int32(v) => (FieldType::Int32, u32::from_le_bytes(v.to_le_bytes())),
            GffValue::Single(v) => (FieldType::Single, v.to_bits()),
            GffValue::StrRef(v) => (FieldType::StrRef, u32::from_le_bytes(v.raw().to_le_bytes())),
            GffValue::UInt64(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                self.field_data.extend_from_slice(&v.to_le_bytes());
                (FieldType::UInt64, offset)
            }
            GffValue::Int64(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                self.field_data.extend_from_slice(&v.to_le_bytes());
                (FieldType::Int64, offset)
            }
            GffValue::Double(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                self.field_data.extend_from_slice(&v.to_le_bytes());
                (FieldType::Double, offset)
            }
            GffValue::String(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                let encoded = encode_with_context(v, "string field".into(), DEFAULT_TEXT_ENCODING)?;
                push_u32(
                    &mut self.field_data,
                    to_u32(encoded.len(), "string_length")?,
                );
                self.field_data.extend_from_slice(&encoded);
                (FieldType::String, offset)
            }
            GffValue::ResRef(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                let encoded = encode_with_context(v, "resref field".into(), DEFAULT_TEXT_ENCODING)?;
                let len_u8 = u8::try_from(encoded.len())
                    .map_err(|_| GffBinaryError::ValueOverflow("resref_length"))?;
                self.field_data.push(len_u8);
                self.field_data.extend_from_slice(&encoded);
                (FieldType::ResRef, offset)
            }
            GffValue::LocalizedString(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                let mut payload = Vec::new();
                push_u32(
                    &mut payload,
                    u32::from_le_bytes(v.string_ref.raw().to_le_bytes()),
                );
                push_u32(
                    &mut payload,
                    to_u32(v.substrings.len(), "locstring_substring_count")?,
                );
                for (substring_index, substring) in v.substrings.iter().enumerate() {
                    push_u32(&mut payload, substring.string_id);
                    let language_id = substring.string_id / 2;
                    let encoding = text_encoding_for_language(language_id)
                        // Optional enhancement track: language IDs 70..=72
                        // remain unsupported by default because they are not
                        // required for vanilla K1/K2 parity.
                        .map_err(|err| {
                            GffBinaryError::UnsupportedLanguageEncoding(err.language_id.raw())
                        })?;
                    let encoded = encode_with_context(
                        &substring.text,
                        format!("locstring[{substring_index}] text"),
                        encoding,
                    )?;
                    push_u32(
                        &mut payload,
                        to_u32(encoded.len(), "locstring_substring_length")?,
                    );
                    payload.extend_from_slice(&encoded);
                }
                push_u32(
                    &mut self.field_data,
                    to_u32(payload.len(), "locstring_payload_size")?,
                );
                self.field_data.extend_from_slice(&payload);
                (FieldType::LocalizedString, offset)
            }
            GffValue::Binary(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                push_u32(&mut self.field_data, to_u32(v.len(), "binary_length")?);
                self.field_data.extend_from_slice(v);
                (FieldType::Binary, offset)
            }
            GffValue::Struct(v) => (FieldType::Struct, self.build_struct(v)?),
            GffValue::List(v) => {
                let offset = to_u32(self.list_indices.len(), "list_indices_offset")?;
                push_u32(&mut self.list_indices, to_u32(v.len(), "list_count")?);
                // Reserve contiguous index slots first so nested list writes
                // inside list structs cannot interleave and corrupt this list.
                let indices_base = self.list_indices.len();
                self.list_indices.resize(
                    indices_base
                        .checked_add(
                            v.len()
                                .checked_mul(4)
                                .ok_or(GffBinaryError::ValueOverflow("list_indices_size"))?,
                        )
                        .ok_or(GffBinaryError::ValueOverflow("list_indices_size"))?,
                    0,
                );
                for (index, item) in v.iter().enumerate() {
                    let struct_index = self.build_struct(item)?;
                    let slot = indices_base
                        .checked_add(
                            index
                                .checked_mul(4)
                                .ok_or(GffBinaryError::ValueOverflow("list_index_slot"))?,
                        )
                        .ok_or(GffBinaryError::ValueOverflow("list_index_slot"))?;
                    self.list_indices[slot..slot + 4].copy_from_slice(&struct_index.to_le_bytes());
                }
                (FieldType::List, offset)
            }
            GffValue::Vector4(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                for value in v {
                    self.field_data.extend_from_slice(&value.to_le_bytes());
                }
                (FieldType::Vector4, offset)
            }
            GffValue::Vector3(v) => {
                let offset = to_u32(self.field_data.len(), "field_data_offset")?;
                for value in v {
                    self.field_data.extend_from_slice(&value.to_le_bytes());
                }
                (FieldType::Vector3, offset)
            }
        };
        Ok(payload)
    }

    fn label_index(&mut self, label: &str) -> Result<u32, GffBinaryError> {
        if let Some(existing) = self.label_indices.get(label) {
            return Ok(*existing);
        }
        let encoded =
            encode_with_context(label, format!("label `{label}`"), DEFAULT_TEXT_ENCODING)?;
        if encoded.len() > LABEL_SIZE {
            return Err(GffBinaryError::LabelTooLong {
                label: label.to_string(),
                len: encoded.len(),
                max: LABEL_SIZE,
            });
        }
        let index = to_u32(self.labels.len(), "label_index")?;
        self.labels.push(label.to_string());
        self.label_indices.insert(label.to_string(), index);
        Ok(index)
    }
}

fn parse_header(bytes: &[u8]) -> Result<GffHeader, GffBinaryError> {
    if bytes.len() < GFF_HEADER_SIZE {
        return Err(GffBinaryError::InvalidHeader(
            "file smaller than GFF header".into(),
        ));
    }
    let file_type = binary::read_fourcc(bytes, 0)?;
    let version = binary::read_fourcc(bytes, 4)?;
    binary::expect_fourcc(version, GFF_VERSION_V32).map_err(GffBinaryError::InvalidVersion)?;

    let struct_offset = to_usize(binary::read_u32(bytes, 8)?, "struct_offset")?;
    let struct_count = to_usize(binary::read_u32(bytes, 12)?, "struct_count")?;
    let field_offset = to_usize(binary::read_u32(bytes, 16)?, "field_offset")?;
    let field_count = to_usize(binary::read_u32(bytes, 20)?, "field_count")?;
    let label_offset = to_usize(binary::read_u32(bytes, 24)?, "label_offset")?;
    let label_count = to_usize(binary::read_u32(bytes, 28)?, "label_count")?;
    let field_data_offset = to_usize(binary::read_u32(bytes, 32)?, "field_data_offset")?;
    let field_data_count = to_usize(binary::read_u32(bytes, 36)?, "field_data_count")?;
    let field_indices_offset = to_usize(binary::read_u32(bytes, 40)?, "field_indices_offset")?;
    let field_indices_count = to_usize(binary::read_u32(bytes, 44)?, "field_indices_count")?;
    let list_indices_offset = to_usize(binary::read_u32(bytes, 48)?, "list_indices_offset")?;
    let list_indices_count = to_usize(binary::read_u32(bytes, 52)?, "list_indices_count")?;

    check_table_bounds(
        bytes.len(),
        struct_offset,
        struct_count
            .checked_mul(STRUCT_ENTRY_SIZE)
            .ok_or(GffBinaryError::InvalidHeader(
                "struct table size overflow".into(),
            ))?,
        "struct table",
    )?;
    check_table_bounds(
        bytes.len(),
        field_offset,
        field_count
            .checked_mul(FIELD_ENTRY_SIZE)
            .ok_or(GffBinaryError::InvalidHeader(
                "field table size overflow".into(),
            ))?,
        "field table",
    )?;
    check_table_bounds(
        bytes.len(),
        label_offset,
        label_count
            .checked_mul(LABEL_SIZE)
            .ok_or(GffBinaryError::InvalidHeader(
                "label table size overflow".into(),
            ))?,
        "label table",
    )?;
    check_table_bounds(
        bytes.len(),
        field_data_offset,
        field_data_count,
        "field data",
    )?;
    check_table_bounds(
        bytes.len(),
        field_indices_offset,
        field_indices_count,
        "field indices",
    )?;
    check_table_bounds(
        bytes.len(),
        list_indices_offset,
        list_indices_count,
        "list indices",
    )?;

    if struct_count == 0 {
        return Err(GffBinaryError::InvalidHeader(
            "struct table is empty (missing root struct)".into(),
        ));
    }

    Ok(GffHeader {
        file_type,
        struct_offset,
        struct_count,
        field_offset,
        field_count,
        label_offset,
        label_count,
        field_data_offset,
        field_data_count,
        field_indices_offset,
        field_indices_count,
        list_indices_offset,
        list_indices_count,
    })
}

fn read_labels(bytes: &[u8], header: &GffHeader) -> Result<Vec<String>, GffBinaryError> {
    let mut labels = Vec::with_capacity(header.label_count);
    for label_index in 0..header.label_count {
        let offset = header
            .label_offset
            .checked_add(
                label_index
                    .checked_mul(LABEL_SIZE)
                    .ok_or_else(|| GffBinaryError::InvalidHeader("label offset overflow".into()))?,
            )
            .ok_or_else(|| GffBinaryError::InvalidHeader("label base overflow".into()))?;
        let raw = bytes
            .get(offset..offset + LABEL_SIZE)
            .ok_or_else(|| GffBinaryError::InvalidHeader("label slice out of range".into()))?;
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(LABEL_SIZE);
        let label = decode_text_strict(&raw[..end], DEFAULT_TEXT_ENCODING).map_err(|source| {
            GffBinaryError::TextDecoding {
                context: format!("label[{label_index}]"),
                source,
            }
        })?;
        labels.push(label);
    }
    Ok(labels)
}

fn read_u64_at_field_data(parser: &GffParser<'_>, offset: u32) -> Result<u64, GffBinaryError> {
    let offset = to_usize(offset, "field_data_offset")?;
    let absolute = parser
        .header
        .field_data_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("field data absolute offset overflow".into()))?;
    let end_rel = offset
        .checked_add(8)
        .ok_or_else(|| GffBinaryError::InvalidData("field data u64 end overflow".into()))?;
    if end_rel > parser.header.field_data_count {
        return Err(GffBinaryError::InvalidData(
            "field data u64 read out of range".into(),
        ));
    }
    Ok(binary::read_u64(parser.bytes, absolute)?)
}

fn read_sized_string(
    parser: &GffParser<'_>,
    offset: u32,
    context: String,
) -> Result<String, GffBinaryError> {
    let offset = to_usize(offset, "field_data_offset")?;
    let base = parser
        .header
        .field_data_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("string base overflow".into()))?;
    let len = to_usize(binary::read_u32(parser.bytes, base)?, "string_length")?;
    let data_rel_end = offset
        .checked_add(4)
        .and_then(|v| v.checked_add(len))
        .ok_or_else(|| GffBinaryError::InvalidData("string end overflow".into()))?;
    if data_rel_end > parser.header.field_data_count {
        return Err(GffBinaryError::InvalidData(
            "string payload exceeds field data bounds".into(),
        ));
    }
    let data_start = base + 4;
    let raw = parser
        .bytes
        .get(data_start..data_start + len)
        .ok_or_else(|| GffBinaryError::InvalidData("string bytes out of range".into()))?;
    decode_text_strict(raw, DEFAULT_TEXT_ENCODING)
        .map_err(|source| GffBinaryError::TextDecoding { context, source })
}

fn read_sized_string_u8(
    parser: &GffParser<'_>,
    offset: u32,
    context: String,
) -> Result<String, GffBinaryError> {
    let offset = to_usize(offset, "field_data_offset")?;
    let base = parser
        .header
        .field_data_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("resref base overflow".into()))?;
    let len =
        usize::from(*parser.bytes.get(base).ok_or_else(|| {
            GffBinaryError::InvalidData("resref length byte out of range".into())
        })?);
    let data_rel_end = offset
        .checked_add(1)
        .and_then(|v| v.checked_add(len))
        .ok_or_else(|| GffBinaryError::InvalidData("resref end overflow".into()))?;
    if data_rel_end > parser.header.field_data_count {
        return Err(GffBinaryError::InvalidData(
            "resref payload exceeds field data bounds".into(),
        ));
    }
    let data_start = base + 1;
    let raw = parser
        .bytes
        .get(data_start..data_start + len)
        .ok_or_else(|| GffBinaryError::InvalidData("resref bytes out of range".into()))?;
    decode_text_strict(raw, DEFAULT_TEXT_ENCODING)
        .map_err(|source| GffBinaryError::TextDecoding { context, source })
}

fn read_binary_blob(parser: &GffParser<'_>, offset: u32) -> Result<Vec<u8>, GffBinaryError> {
    let offset = to_usize(offset, "field_data_offset")?;
    let base = parser
        .header
        .field_data_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("binary base overflow".into()))?;
    let len = to_usize(binary::read_u32(parser.bytes, base)?, "binary_length")?;
    let data_rel_end = offset
        .checked_add(4)
        .and_then(|v| v.checked_add(len))
        .ok_or_else(|| GffBinaryError::InvalidData("binary end overflow".into()))?;
    if data_rel_end > parser.header.field_data_count {
        return Err(GffBinaryError::InvalidData(
            "binary payload exceeds field data bounds".into(),
        ));
    }
    let data_start = base + 4;
    let raw = parser
        .bytes
        .get(data_start..data_start + len)
        .ok_or_else(|| GffBinaryError::InvalidData("binary bytes out of range".into()))?;
    Ok(raw.to_vec())
}

fn read_vector4(parser: &GffParser<'_>, offset: u32) -> Result<[f32; 4], GffBinaryError> {
    let offset = to_usize(offset, "field_data_offset")?;
    let base = parser
        .header
        .field_data_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("vector4 base overflow".into()))?;
    let end_rel = offset
        .checked_add(16)
        .ok_or_else(|| GffBinaryError::InvalidData("vector4 end overflow".into()))?;
    if end_rel > parser.header.field_data_count {
        return Err(GffBinaryError::InvalidData(
            "vector4 exceeds field data bounds".into(),
        ));
    }
    Ok([
        binary::read_f32(parser.bytes, base)?,
        binary::read_f32(parser.bytes, base + 4)?,
        binary::read_f32(parser.bytes, base + 8)?,
        binary::read_f32(parser.bytes, base + 12)?,
    ])
}

fn read_vector3(parser: &GffParser<'_>, offset: u32) -> Result<[f32; 3], GffBinaryError> {
    let offset = to_usize(offset, "field_data_offset")?;
    let base = parser
        .header
        .field_data_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("vector3 base overflow".into()))?;
    let end_rel = offset
        .checked_add(12)
        .ok_or_else(|| GffBinaryError::InvalidData("vector3 end overflow".into()))?;
    if end_rel > parser.header.field_data_count {
        return Err(GffBinaryError::InvalidData(
            "vector3 exceeds field data bounds".into(),
        ));
    }
    Ok([
        binary::read_f32(parser.bytes, base)?,
        binary::read_f32(parser.bytes, base + 4)?,
        binary::read_f32(parser.bytes, base + 8)?,
    ])
}

fn read_struct_list(
    parser: &GffParser<'_>,
    offset: u32,
    depth: usize,
) -> Result<Vec<GffStruct>, GffBinaryError> {
    let offset = to_usize(offset, "list_indices_offset")?;
    let count_base = parser
        .header
        .list_indices_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("list base overflow".into()))?;
    if offset
        .checked_add(4)
        .is_none_or(|end| end > parser.header.list_indices_count)
    {
        return Err(GffBinaryError::InvalidData(
            "list count read out of range".into(),
        ));
    }
    let count = to_usize(binary::read_u32(parser.bytes, count_base)?, "list_count")?;
    let list_entries_size = count
        .checked_mul(4)
        .ok_or_else(|| GffBinaryError::InvalidData("list entries size overflow".into()))?;
    if offset
        .checked_add(4)
        .and_then(|v| v.checked_add(list_entries_size))
        .is_none_or(|end| end > parser.header.list_indices_count)
    {
        return Err(GffBinaryError::InvalidData(
            "list entries out of range".into(),
        ));
    }
    let mut out = Vec::with_capacity(count);
    let entries_base = count_base + 4;
    for index in 0..count {
        let struct_index = to_usize(
            binary::read_u32(parser.bytes, entries_base + index * 4)?,
            "list_struct_index",
        )?;
        out.push(parser.read_struct(struct_index, depth + 1)?);
    }
    Ok(out)
}

fn read_localized_string(
    parser: &GffParser<'_>,
    offset: u32,
    field_index: usize,
) -> Result<GffLocalizedString, GffBinaryError> {
    let offset = to_usize(offset, "field_data_offset")?;
    let base = parser
        .header
        .field_data_offset
        .checked_add(offset)
        .ok_or_else(|| GffBinaryError::InvalidData("locstring base overflow".into()))?;
    let total_size = to_usize(
        binary::read_u32(parser.bytes, base)?,
        "locstring_total_size",
    )?;
    let payload_rel_start = offset
        .checked_add(4)
        .ok_or_else(|| GffBinaryError::InvalidData("locstring payload start overflow".into()))?;
    let payload_rel_end = payload_rel_start
        .checked_add(total_size)
        .ok_or_else(|| GffBinaryError::InvalidData("locstring payload end overflow".into()))?;
    if payload_rel_end > parser.header.field_data_count {
        return Err(GffBinaryError::InvalidData(format!(
            "locstring payload out of range for field[{field_index}]"
        )));
    }

    let payload_start = base + 4;
    let string_ref = StrRef::from_raw(read_i32(parser.bytes, payload_start)?);
    let substring_count = to_usize(
        binary::read_u32(parser.bytes, payload_start + 4)?,
        "substring_count",
    )?;
    let mut cursor = payload_start + 8;
    let payload_end = payload_start + total_size;
    let mut substrings = Vec::with_capacity(substring_count);

    for substring_index in 0..substring_count {
        if cursor.checked_add(8).is_none_or(|end| end > payload_end) {
            return Err(GffBinaryError::InvalidData(format!(
                "locstring header truncated at substring {substring_index}"
            )));
        }
        let string_id = binary::read_u32(parser.bytes, cursor)?;
        let length = to_usize(
            binary::read_u32(parser.bytes, cursor + 4)?,
            "substring_length",
        )?;
        cursor += 8;
        if cursor
            .checked_add(length)
            .is_none_or(|end| end > payload_end)
        {
            return Err(GffBinaryError::InvalidData(format!(
                "locstring substring bytes out of range at index {substring_index}"
            )));
        }
        let bytes = parser.bytes.get(cursor..cursor + length).ok_or_else(|| {
            GffBinaryError::InvalidData("locstring substring slice invalid".into())
        })?;
        let language_id = string_id / 2;
        let encoding = text_encoding_for_language(language_id)
            // Optional enhancement track: language IDs 70..=72 remain
            // unsupported by default because they are not required for
            // vanilla K1/K2 parity.
            .map_err(|err| GffBinaryError::UnsupportedLanguageEncoding(err.language_id.raw()))?;
        let text =
            decode_text_strict(bytes, encoding).map_err(|source| GffBinaryError::TextDecoding {
                context: format!("field[{field_index}] locstring[{substring_index}]"),
                source,
            })?;
        substrings.push(GffLocalizedSubstring { string_id, text });
        cursor += length;
    }

    if cursor != payload_end {
        return Err(GffBinaryError::InvalidData(format!(
            "locstring payload has {} trailing bytes",
            payload_end - cursor
        )));
    }

    Ok(GffLocalizedString {
        string_ref,
        substrings,
    })
}

fn check_table_bounds(
    total_len: usize,
    offset: usize,
    size: usize,
    table_name: &str,
) -> Result<(), GffBinaryError> {
    binary::check_range_in_bounds(total_len, offset, size, table_name)?;
    Ok(())
}

fn to_u32(value: usize, name: &'static str) -> Result<u32, GffBinaryError> {
    u32::try_from(value).map_err(|_| GffBinaryError::ValueOverflow(name))
}

fn to_usize(value: u32, name: &'static str) -> Result<usize, GffBinaryError> {
    binary::checked_to_usize(value, name).map_err(|_| {
        GffBinaryError::InvalidData(format!("{name} does not fit target platform usize"))
    })
}

fn encode_with_context(
    text: &str,
    context: String,
    encoding: TextEncoding,
) -> Result<Vec<u8>, GffBinaryError> {
    encode_text(text, encoding).map_err(|source| GffBinaryError::TextEncoding { context, source })
}

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn read_i32(bytes: &[u8], offset: usize) -> Result<i32, GffBinaryError> {
    let bits = binary::read_u32(bytes, offset)?;
    Ok(i32::from_le_bytes(bits.to_le_bytes()))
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
    ///
    /// Uses an adjacently tagged representation: `{ "type": "...", "value": ... }`.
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
        #[serde(with = "base64_bytes")]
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
            let file_type = String::from_utf8_lossy(&gff.file_type).to_string();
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
                fields.insert(field.label.clone(), GffValueDto::from(&field.value));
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
                    label,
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
                GffValue::ResRef(x) => Self::ResRef(x.clone()),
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
                GffValueDto::ResRef(x) => Self::ResRef(x),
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

    mod base64_bytes {
        use serde::{Deserialize, Deserializer, Serializer};

        pub fn serialize<S>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            // Simple hex encoding for binary blobs for now, or base64?
            // Hex is easier to read/debug for small blobs.
            // But serde_json doesn't have native byte array support.
            // Let's use a simple hex string.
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
                write!(&mut s, "{:02X}", b).unwrap();
            }
            s
        }

        fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
            if s.len() % 2 != 0 {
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
    use super::*;

    const PYKOTOR_TEST_GFF: &[u8] = include_bytes!("../../fixtures/test.gff");
    const PYKOTOR_TEST_UTC: &[u8] = include_bytes!("../../fixtures/test.utc");

    #[test]
    fn roundtrip_gff_binary_with_all_core_field_variants() {
        let mut root = GffStruct::new(-1);
        root.push_field("uint8", GffValue::UInt8(255));
        root.push_field("int8", GffValue::Int8(-127));
        root.push_field("uint16", GffValue::UInt16(65535));
        root.push_field("int16", GffValue::Int16(-32768));
        root.push_field("uint32", GffValue::UInt32(u32::MAX));
        root.push_field("int32", GffValue::Int32(i32::MIN));
        root.push_field("uint64", GffValue::UInt64(4_294_967_296));
        root.push_field("int64", GffValue::Int64(2_147_483_647));
        root.push_field("single", GffValue::Single(12.34567));
        root.push_field("double", GffValue::Double(12.345678901234));
        root.push_field("string", GffValue::String("abcdefghij123456789".into()));
        root.push_field("resref", GffValue::ResRef("resref01".into()));
        root.push_field(
            "locstring",
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: StrRef::invalid(),
                substrings: vec![
                    GffLocalizedSubstring {
                        string_id: 0,
                        text: "male_eng".into(),
                    },
                    GffLocalizedSubstring {
                        string_id: 5,
                        text: "fem_german".into(),
                    },
                ],
            }),
        );
        root.push_field("binary", GffValue::Binary(b"binarydata".to_vec()));
        root.push_field("orientation", GffValue::Vector4([1.0, 2.0, 3.0, 4.0]));
        root.push_field("position", GffValue::Vector3([11.0, 22.0, 33.0]));

        let mut child = GffStruct::new(0);
        child.push_field("child_uint8", GffValue::UInt8(4));
        root.push_field("child_struct", GffValue::Struct(Box::new(child)));
        root.push_field(
            "list",
            GffValue::List(vec![GffStruct::new(1), GffStruct::new(2)]),
        );

        let original = Gff::generic(root);
        let bytes = write_gff_to_vec(&original).expect("write should succeed");
        let parsed = read_gff_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, original);
    }

    #[test]
    fn parses_pykotor_binary_fixture() {
        let gff = read_gff_from_bytes(PYKOTOR_TEST_GFF).expect("fixture should parse");
        assert_eq!(gff.file_type, *b"GFF ");

        assert_eq!(find_field(&gff.root, "uint8"), &GffValue::UInt8(255));
        assert_eq!(find_field(&gff.root, "int8"), &GffValue::Int8(-127));
        assert_eq!(find_field(&gff.root, "uint16"), &GffValue::UInt16(65535));
        assert_eq!(find_field(&gff.root, "int16"), &GffValue::Int16(-32768));
        assert_eq!(find_field(&gff.root, "uint32"), &GffValue::UInt32(u32::MAX));
        assert_eq!(find_field(&gff.root, "int32"), &GffValue::Int32(i32::MIN));
        assert_eq!(
            find_field(&gff.root, "uint64"),
            &GffValue::UInt64(4_294_967_296)
        );
        assert_eq!(
            find_field(&gff.root, "string"),
            &GffValue::String("abcdefghij123456789".into())
        );
        assert_eq!(
            find_field(&gff.root, "resref"),
            &GffValue::ResRef("resref01".into())
        );
        match find_field(&gff.root, "locstring") {
            GffValue::LocalizedString(loc) => {
                assert_eq!(loc.string_ref, StrRef::invalid());
                assert_eq!(loc.substrings.len(), 2);
                assert_eq!(loc.substrings[0].text, "male_eng");
                assert_eq!(loc.substrings[1].text, "fem_german");
            }
            other => panic!("expected localized string, got {other:?}"),
        }
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_gff_from_bytes(PYKOTOR_TEST_GFF).expect("read should succeed");
        let bytes = write_gff_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_gff_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn writer_is_deterministic_for_parsed_fixture() {
        let parsed = read_gff_from_bytes(PYKOTOR_TEST_GFF).expect("fixture should parse");
        let first = write_gff_to_vec(&parsed).expect("first write should succeed");
        let second = write_gff_to_vec(&parsed).expect("second write should succeed");
        assert_eq!(first, second, "canonical GFF writer output drifted");
    }

    #[test]
    fn roundtrip_preserves_list_order_and_struct_ids() {
        let mut first = GffStruct::new(500);
        first.push_field("marker", GffValue::UInt16(11));

        let mut second = GffStruct::new(2);
        second.push_field("marker", GffValue::UInt16(22));

        let mut third = GffStruct::new(9_999);
        third.push_field("marker", GffValue::UInt16(33));

        let mut root = GffStruct::new(-1);
        root.push_field("ordered", GffValue::List(vec![first, second, third]));

        let gff = Gff::generic(root);
        let bytes = write_gff_to_vec(&gff).expect("write should succeed");
        let reparsed = read_gff_from_bytes(&bytes).expect("read should succeed");

        let list = find_list(&reparsed.root, "ordered");
        assert_eq!(list_struct_ids(list), vec![500, 2, 9_999]);
        assert_eq!(list_u16_field(list, "marker"), vec![11, 22, 33]);
    }

    #[test]
    fn utc_fixture_roundtrip_preserves_list_indices_and_values() {
        let parsed = read_gff_from_bytes(PYKOTOR_TEST_UTC).expect("fixture should parse");
        let bytes = write_gff_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_gff_from_bytes(&bytes).expect("re-read should succeed");

        for label in ["FeatList", "Equip_ItemList", "ItemList", "ClassList"] {
            assert_eq!(
                list_struct_ids(find_list(&parsed.root, label)),
                list_struct_ids(find_list(&reparsed.root, label)),
                "list struct_id order changed for {label}"
            );
        }

        assert_eq!(
            list_u16_field(find_list(&parsed.root, "FeatList"), "Feat"),
            list_u16_field(find_list(&reparsed.root, "FeatList"), "Feat")
        );
        assert_eq!(
            list_resref_field(find_list(&parsed.root, "Equip_ItemList"), "EquippedRes"),
            list_resref_field(find_list(&reparsed.root, "Equip_ItemList"), "EquippedRes")
        );
        assert_eq!(
            list_resref_field(find_list(&parsed.root, "ItemList"), "InventoryRes"),
            list_resref_field(find_list(&reparsed.root, "ItemList"), "InventoryRes")
        );
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; GFF_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"GFF ");
        bytes[4..8].copy_from_slice(b"V9.9");
        let err = read_gff_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, GffBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; GFF_HEADER_SIZE - 1];
        let err = read_gff_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, GffBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_unknown_field_type() {
        let mut bytes = PYKOTOR_TEST_GFF.to_vec();
        let field_offset =
            u32::from_le_bytes(bytes[16..20].try_into().expect("field offset bytes")) as usize;
        bytes[field_offset..field_offset + 4].copy_from_slice(&99_u32.to_le_bytes());

        let err = read_gff_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, GffBinaryError::InvalidFieldType(99)));
    }

    #[test]
    fn writer_rejects_too_long_labels() {
        let mut root = GffStruct::new(-1);
        root.push_field("this_label_is_too_long", GffValue::UInt32(1));
        let gff = Gff::generic(root);

        let err = write_gff_to_vec(&gff).expect_err("must fail");
        assert!(matches!(err, GffBinaryError::LabelTooLong { .. }));
    }

    #[test]
    fn writer_rejects_unsupported_locstring_language_ids() {
        let mut root = GffStruct::new(-1);
        root.push_field(
            "locstring",
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: StrRef::invalid(),
                substrings: vec![GffLocalizedSubstring {
                    string_id: 140,
                    text: "test".into(),
                }],
            }),
        );
        let gff = Gff::generic(root);

        let err = write_gff_to_vec(&gff).expect_err("must fail");
        assert!(matches!(
            err,
            GffBinaryError::UnsupportedLanguageEncoding(70)
        ));
    }

    fn find_field<'a>(structure: &'a GffStruct, label: &str) -> &'a GffValue {
        structure
            .field(label)
            .unwrap_or_else(|| panic!("missing field {label}"))
    }

    fn find_list<'a>(structure: &'a GffStruct, label: &str) -> &'a [GffStruct] {
        match structure.field(label) {
            Some(GffValue::List(values)) => values.as_slice(),
            Some(other) => panic!("field {label} is not a list: {other:?}"),
            None => panic!("missing list field {label}"),
        }
    }

    fn list_struct_ids(list: &[GffStruct]) -> Vec<i32> {
        list.iter().map(|entry| entry.struct_id).collect::<Vec<_>>()
    }

    fn list_u16_field(list: &[GffStruct], label: &str) -> Vec<u16> {
        list.iter()
            .map(|entry| match entry.field(label) {
                Some(GffValue::UInt16(value)) => *value,
                Some(other) => panic!("field {label} is not UInt16: {other:?}"),
                None => panic!("missing field {label}"),
            })
            .collect::<Vec<_>>()
    }

    fn list_resref_field(list: &[GffStruct], label: &str) -> Vec<String> {
        list.iter()
            .map(|entry| match entry.field(label) {
                Some(GffValue::ResRef(value)) => value.clone(),
                Some(other) => panic!("field {label} is not ResRef: {other:?}"),
                None => panic!("missing field {label}"),
            })
            .collect::<Vec<_>>()
    }
}
