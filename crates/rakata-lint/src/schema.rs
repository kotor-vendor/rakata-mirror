//! Schema types and generic validation engine.
//!
//! Each GFF resource type has a static schema — an array of [`FieldSchema`]
//! entries derived from Phase 0 engine audits. The [`validate_schema`] function
//! walks a parsed [`GffStruct`] against its schema, producing diagnostics for
//! type mismatches, missing required fields, and unrecognized fields.

use rakata_formats::gff::{GffStruct, GffValue};

use crate::diagnostic::{LintDiagnostic, Severity};

/// Expected GFF field type, matching the variants of [`GffValue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GffType {
    /// `BYTE` — unsigned 8-bit integer.
    UInt8,
    /// `CHAR` — signed 8-bit integer.
    Int8,
    /// `WORD` — unsigned 16-bit integer.
    UInt16,
    /// `SHORT` — signed 16-bit integer.
    Int16,
    /// `DWORD` — unsigned 32-bit integer.
    UInt32,
    /// `INT` — signed 32-bit integer.
    Int32,
    /// `DWORD64` — unsigned 64-bit integer.
    UInt64,
    /// `INT64` — signed 64-bit integer.
    Int64,
    /// `FLOAT` — 32-bit float.
    Single,
    /// `DOUBLE` — 64-bit float.
    Double,
    /// `CExoString` — variable-length string.
    String,
    /// `CResRef` — resource reference (max 16 chars).
    ResRef,
    /// `CExoLocString` — localized string with optional StrRef.
    LocalizedString,
    /// `VOID` — raw binary data.
    Binary,
    /// Nested struct.
    Struct,
    /// List of structs.
    List,
}

impl GffType {
    /// Human-readable name for error messages.
    pub fn name(self) -> &'static str {
        match self {
            GffType::UInt8 => "BYTE",
            GffType::Int8 => "CHAR",
            GffType::UInt16 => "WORD",
            GffType::Int16 => "SHORT",
            GffType::UInt32 => "DWORD",
            GffType::Int32 => "INT",
            GffType::UInt64 => "DWORD64",
            GffType::Int64 => "INT64",
            GffType::Single => "FLOAT",
            GffType::Double => "DOUBLE",
            GffType::String => "CExoString",
            GffType::ResRef => "CResRef",
            GffType::LocalizedString => "CExoLocString",
            GffType::Binary => "VOID",
            GffType::Struct => "Struct",
            GffType::List => "List",
        }
    }
}

/// Schema definition for a single GFF field.
#[derive(Debug, Clone)]
pub struct FieldSchema {
    /// GFF field label (e.g., `"Tag"`, `"Appearance_Type"`).
    pub label: &'static str,
    /// Expected GFF value type.
    pub expected_type: GffType,
    /// Whether the field is required for the engine to function correctly.
    ///
    /// Missing required fields produce [`Severity::Warning`] diagnostics
    /// (the engine typically falls back to a default, but the modder likely
    /// intended to set the field).
    pub required: bool,
}

/// Validate a [`GffStruct`] against a field schema.
///
/// Returns diagnostics for:
/// - **Type mismatches** (`SCHEMA-001`): field exists but has wrong GFF type.
/// - **Missing required fields** (`SCHEMA-002`): required field not present.
/// - **Unrecognized fields** (`SCHEMA-003`): field not in schema (may be
///   toolset-only, K2, or a typo).
pub fn validate_schema(
    root: &GffStruct,
    schema: &[FieldSchema],
    _type_prefix: &str,
) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // Check each field present in the GFF against the schema.
    for field in &root.fields {
        if let Some(expected) = schema.iter().find(|s| s.label == field.label) {
            // Field is recognized — check type.
            let actual_type = gff_value_type(&field.value);
            if actual_type != expected.expected_type {
                diagnostics.push(LintDiagnostic {
                    rule_id: "SCHEMA-001",
                    field: field.label.clone(),
                    severity: Severity::Warning,
                    message: format!(
                        "expected {} but found {}",
                        expected.expected_type.name(),
                        actual_type.name(),
                    ),
                });
            }
        } else {
            // Field not in schema — may be toolset-only, K2, or a typo.
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-003",
                field: field.label.clone(),
                severity: Severity::Info,
                message: "field not recognized by K1 engine".to_string(),
            });
        }
    }

    // Check for missing required fields.
    for entry in schema {
        if entry.required && root.field(entry.label).is_none() {
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-002",
                field: entry.label.to_string(),
                severity: Severity::Warning,
                message: format!(
                    "required {} field missing",
                    entry.expected_type.name(),
                ),
            });
        }
    }

    diagnostics
}

/// Map a [`GffValue`] variant to its corresponding [`GffType`].
fn gff_value_type(value: &GffValue) -> GffType {
    match value {
        GffValue::UInt8(_) => GffType::UInt8,
        GffValue::Int8(_) => GffType::Int8,
        GffValue::UInt16(_) => GffType::UInt16,
        GffValue::Int16(_) => GffType::Int16,
        GffValue::UInt32(_) => GffType::UInt32,
        GffValue::Int32(_) => GffType::Int32,
        GffValue::UInt64(_) => GffType::UInt64,
        GffValue::Int64(_) => GffType::Int64,
        GffValue::Single(_) => GffType::Single,
        GffValue::Double(_) => GffType::Double,
        GffValue::String(_) => GffType::String,
        GffValue::ResRef(_) => GffType::ResRef,
        GffValue::LocalizedString(_) => GffType::LocalizedString,
        GffValue::Binary(_) => GffType::Binary,
        GffValue::Struct(_) => GffType::Struct,
        GffValue::List(_) => GffType::List,
        GffValue::Vector4(_) => GffType::Binary, // engine doesn't use Vector4 in GFF generics
        GffValue::Vector3(_) => GffType::Binary, // engine doesn't use Vector3 in GFF generics
        GffValue::StrRef(_) => GffType::UInt32,  // StrRef is stored as DWORD
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff::{GffField, GffLocalizedString};

    fn make_struct(fields: Vec<(&str, GffValue)>) -> GffStruct {
        GffStruct {
            struct_id: -1,
            fields: fields
                .into_iter()
                .map(|(label, value)| GffField {
                    label: label.to_string(),
                    value,
                })
                .collect(),
        }
    }

    #[test]
    fn type_mismatch_detected() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            required: false,
        }];
        // Put a DWORD where CExoString is expected.
        let root = make_struct(vec![("Tag", GffValue::UInt32(42))]);
        let diags = validate_schema(&root, schema, "TEST");

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-001");
        assert_eq!(diags[0].field, "Tag");
        assert_eq!(diags[0].severity, Severity::Warning);
    }

    #[test]
    fn correct_type_produces_no_diagnostic() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            required: false,
        }];
        let root = make_struct(vec![("Tag", GffValue::String("hello".into()))]);
        let diags = validate_schema(&root, schema, "TEST");

        assert!(diags.is_empty());
    }

    #[test]
    fn missing_required_field_detected() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            required: true,
        }];
        let root = make_struct(vec![]);
        let diags = validate_schema(&root, schema, "TEST");

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-002");
        assert_eq!(diags[0].field, "Tag");
    }

    #[test]
    fn missing_optional_field_ok() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            required: false,
        }];
        let root = make_struct(vec![]);
        let diags = validate_schema(&root, schema, "TEST");

        assert!(diags.is_empty());
    }

    #[test]
    fn unrecognized_field_reported() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            required: false,
        }];
        let root = make_struct(vec![
            ("Tag", GffValue::String("ok".into())),
            ("UnknownField", GffValue::UInt8(1)),
        ]);
        let diags = validate_schema(&root, schema, "TEST");

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-003");
        assert_eq!(diags[0].field, "UnknownField");
        assert_eq!(diags[0].severity, Severity::Info);
    }

    #[test]
    fn localized_string_type_check() {
        let schema = &[FieldSchema {
            label: "LocalizedName",
            expected_type: GffType::LocalizedString,
            required: false,
        }];
        let root = make_struct(vec![(
            "LocalizedName",
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: (-1i32).into(),
                substrings: vec![],
            }),
        )]);
        let diags = validate_schema(&root, schema, "TEST");

        assert!(diags.is_empty());
    }

    #[test]
    fn multiple_issues_collected() {
        let schema = &[
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                required: true,
            },
            FieldSchema {
                label: "Appearance",
                expected_type: GffType::UInt8,
                required: false,
            },
        ];
        // Tag missing (required), Appearance wrong type, Bonus unrecognized.
        let root = make_struct(vec![
            ("Appearance", GffValue::UInt32(999)),
            ("Bonus", GffValue::Int32(5)),
        ]);
        let diags = validate_schema(&root, schema, "TEST");

        assert_eq!(diags.len(), 3);
        let rule_ids: Vec<&str> = diags.iter().map(|d| d.rule_id).collect();
        assert!(rule_ids.contains(&"SCHEMA-001")); // Appearance type mismatch
        assert!(rule_ids.contains(&"SCHEMA-002")); // Tag missing
        assert!(rule_ids.contains(&"SCHEMA-003")); // Bonus unrecognized
    }
}
