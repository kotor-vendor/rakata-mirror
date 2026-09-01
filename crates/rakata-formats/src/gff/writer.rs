//! GFF V3.2 binary writer.

use std::collections::HashMap;
use std::io::{Cursor, Write};

use rakata_core::{encode_text, text_encoding_for_language, TextEncoding};

use super::{
    binary::write_u32, to_u32, FieldType, Gff, GffBinaryError, GffValue, DEFAULT_TEXT_ENCODING,
    FIELD_ENTRY_SIZE, GFF_HEADER_SIZE, GFF_VERSION_V32, LABEL_SIZE, STRUCT_ENTRY_SIZE,
};

/// Writes a GFF in binary V3.2 format.
///
/// # Errors
///
/// [`GffBinaryError::ValueOverflow`] when a table offset or size will not fit
/// its `u32`, naming the field. The whole layout is computed before anything
/// is written, so an overflow leaves the writer untouched.
///
/// [`GffBinaryError::LabelTooLong`] when a label exceeds the 16 bytes the
/// label table gives it, measured after encoding, and
/// [`GffBinaryError::TextEncoding`] when a label or string has no form in its
/// target encoding. [`GffBinaryError::UnsupportedLanguageEncoding`] for a
/// localized substring whose language id maps to no codepage.
///
/// [`GffBinaryError::InvalidData`] when the root struct does not build as
/// index 0, and [`GffBinaryError::Io`] when the writer fails, which can leave
/// a partial file.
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
///
/// # Errors
///
/// Every non-I/O failure [`write_gff`] describes. The `Vec` target has no I/O
/// to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(gff)))]
pub fn write_gff_to_vec(gff: &Gff) -> Result<Vec<u8>, GffBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_gff(&mut cursor, gff)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized gff to vec");
    Ok(bytes)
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
    fn build_struct(&mut self, structure: &super::GffStruct) -> Result<u32, GffBinaryError> {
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

    fn build_field(&mut self, field: &super::GffField) -> Result<u32, GffBinaryError> {
        let field_index = self.fields.len();
        let field_index_u32 = to_u32(field_index, "field_index")?;
        let label_index = self.intern_label(field.label.as_str())?;
        // Reserve the field slot before recursive payload building so parent
        // field indices remain stable when nested structs/lists emit more
        // fields during recursion.
        self.fields.push(TempFieldEntry {
            field_type: 0,
            label_index,
            data_or_offset: 0,
        });
        let (field_type, data_or_offset) = self.encode_field(&field.value)?;
        self.fields[field_index] = TempFieldEntry {
            field_type: u32::from(field_type),
            label_index,
            data_or_offset,
        };
        Ok(field_index_u32)
    }

    fn encode_field(&mut self, value: &GffValue) -> Result<(FieldType, u32), GffBinaryError> {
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
                // ResRef already stores Windows-1252 bytes (the GFF
                // on-disk encoding for resref fields), so they go
                // straight out without going back through encode.
                let encoded = v.as_bytes();
                let len_u8 = u8::try_from(encoded.len())
                    .map_err(|_| GffBinaryError::ValueOverflow("resref_length"))?;
                self.field_data.push(len_u8);
                self.field_data.extend_from_slice(encoded);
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

    fn intern_label(&mut self, label: &str) -> Result<u32, GffBinaryError> {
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
