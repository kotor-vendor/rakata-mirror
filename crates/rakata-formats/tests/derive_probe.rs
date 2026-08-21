//! What the derive can express, exercised once per case.
//!
//! The macro this replaced had a probe keyed on its nineteen width tokens.
//! The derive has no widths: the declared Rust type carries the shape, so the
//! axis is every type the derive handles against every absent-value kind,
//! which is what the matrix below is.
//!
//! # What it proves and what it does not
//!
//! It protects the generated code from regressions. It says nothing about
//! coverage of the format, because it can only carry a type the derive
//! already has. That is the gap that let `f32` be missing from the old
//! macro's widths until a real field needed one, and it is unchanged here.

use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::upsert_field;
use rakata_formats::gff_label;
use rakata_formats::gff_schema::{
    gff_value_type, AbsentDefault, DefaultValue, FieldConstraint, FieldLife, FieldSchema, GffType,
    ReaderSubstitute,
};
use rakata_formats::{GffLocalizedString, GffStruct, GffValue, GffView};

/// Every declared type, carried at `stamped`.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeStamped {
    /// `at_text` at `stamped`.
    #[gff("at_text", life = unexamined, absent = stamped("d", why = "probe.md: stamped on String"))]
    pub at_text: String,
    /// `at_resref` at `stamped`.
    #[gff("at_resref", life = unexamined, absent = stamped("d", why = "probe.md: stamped on ResRef"))]
    pub at_resref: ResRef,
    /// `at_u8` at `stamped`.
    #[gff("at_u8", life = unexamined, absent = stamped(7, why = "probe.md: stamped on u8"))]
    pub at_u8: u8,
    /// `at_u16` at `stamped`.
    #[gff("at_u16", life = unexamined, absent = stamped(7, why = "probe.md: stamped on u16"))]
    pub at_u16: u16,
    /// `at_u32` at `stamped`.
    #[gff("at_u32", life = unexamined, absent = stamped(7, why = "probe.md: stamped on u32"))]
    pub at_u32: u32,
    /// `at_u64` at `stamped`.
    #[gff("at_u64", life = unexamined, absent = stamped(7, why = "probe.md: stamped on u64"))]
    pub at_u64: u64,
    /// `at_i8` at `stamped`.
    #[gff("at_i8", life = unexamined, absent = stamped(-7, why = "probe.md: stamped on i8"))]
    pub at_i8: i8,
    /// `at_i16` at `stamped`.
    #[gff("at_i16", life = unexamined, absent = stamped(-7, why = "probe.md: stamped on i16"))]
    pub at_i16: i16,
    /// `at_i32` at `stamped`.
    #[gff("at_i32", life = unexamined, absent = stamped(-7, why = "probe.md: stamped on i32"))]
    pub at_i32: i32,
    /// `at_f32` at `stamped`.
    #[gff("at_f32", life = unexamined, absent = stamped(0.5, why = "probe.md: stamped on f32"))]
    pub at_f32: f32,
    /// `at_bool` at `stamped`.
    #[gff("at_bool", life = unexamined, absent = stamped(true, why = "probe.md: stamped on bool"))]
    pub at_bool: bool,
    /// `at_locstring` at `stamped`.
    #[gff("at_locstring", life = unexamined, absent = stamped(why = "probe.md: stamped on GffLocalizedString"))]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `stamped`.
    #[gff("at_binary", life = unexamined, absent = stamped(b"\x01\x02", why = "probe.md: stamped on Vec<u8>"))]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `stamped`.
    #[gff("at_vector3", life = unexamined, absent = stamped([1.0, 2.0, 3.0], why = "probe.md: stamped on [f32; 3]"))]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `stamped`.
    #[gff("at_vector4", life = unexamined, absent = stamped([1.0, 2.0, 3.0, 4.0], why = "probe.md: stamped on [f32; 4]"))]
    pub at_vector4: [f32; 4],
}

/// Every declared type, carried at `constructed`.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeConstructed {
    /// `at_text` at `constructed`.
    #[gff("at_text", life = unexamined, absent = constructed("d", why = "probe.md: constructed on String"))]
    pub at_text: String,
    /// `at_resref` at `constructed`.
    #[gff("at_resref", life = unexamined, absent = constructed("d", why = "probe.md: constructed on ResRef"))]
    pub at_resref: ResRef,
    /// `at_u8` at `constructed`.
    #[gff("at_u8", life = unexamined, absent = constructed(7, why = "probe.md: constructed on u8"))]
    pub at_u8: u8,
    /// `at_u16` at `constructed`.
    #[gff("at_u16", life = unexamined, absent = constructed(7, why = "probe.md: constructed on u16"))]
    pub at_u16: u16,
    /// `at_u32` at `constructed`.
    #[gff("at_u32", life = unexamined, absent = constructed(7, why = "probe.md: constructed on u32"))]
    pub at_u32: u32,
    /// `at_u64` at `constructed`.
    #[gff("at_u64", life = unexamined, absent = constructed(7, why = "probe.md: constructed on u64"))]
    pub at_u64: u64,
    /// `at_i8` at `constructed`.
    #[gff("at_i8", life = unexamined, absent = constructed(-7, why = "probe.md: constructed on i8"))]
    pub at_i8: i8,
    /// `at_i16` at `constructed`.
    #[gff("at_i16", life = unexamined, absent = constructed(-7, why = "probe.md: constructed on i16"))]
    pub at_i16: i16,
    /// `at_i32` at `constructed`.
    #[gff("at_i32", life = unexamined, absent = constructed(-7, why = "probe.md: constructed on i32"))]
    pub at_i32: i32,
    /// `at_f32` at `constructed`.
    #[gff("at_f32", life = unexamined, absent = constructed(0.5, why = "probe.md: constructed on f32"))]
    pub at_f32: f32,
    /// `at_bool` at `constructed`.
    #[gff("at_bool", life = unexamined, absent = constructed(true, why = "probe.md: constructed on bool"))]
    pub at_bool: bool,
    /// `at_locstring` at `constructed`.
    #[gff("at_locstring", life = unexamined, absent = constructed(why = "probe.md: constructed on GffLocalizedString"))]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `constructed`.
    #[gff("at_binary", life = unexamined, absent = constructed(b"\x01\x02", why = "probe.md: constructed on Vec<u8>"))]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `constructed`.
    #[gff("at_vector3", life = unexamined, absent = constructed([1.0, 2.0, 3.0], why = "probe.md: constructed on [f32; 3]"))]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `constructed`.
    #[gff("at_vector4", life = unexamined, absent = constructed([1.0, 2.0, 3.0, 4.0], why = "probe.md: constructed on [f32; 4]"))]
    pub at_vector4: [f32; 4],
}

/// Every declared type, carried at `not_a_constant`.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeNotAConstant {
    /// `at_text` at `not_a_constant`.
    #[gff("at_text", life = unexamined, absent = not_a_constant("d", why = "probe.md: not_a_constant on String"))]
    pub at_text: String,
    /// `at_resref` at `not_a_constant`.
    #[gff("at_resref", life = unexamined, absent = not_a_constant("d", why = "probe.md: not_a_constant on ResRef"))]
    pub at_resref: ResRef,
    /// `at_u8` at `not_a_constant`.
    #[gff("at_u8", life = unexamined, absent = not_a_constant(7, why = "probe.md: not_a_constant on u8"))]
    pub at_u8: u8,
    /// `at_u16` at `not_a_constant`.
    #[gff("at_u16", life = unexamined, absent = not_a_constant(7, why = "probe.md: not_a_constant on u16"))]
    pub at_u16: u16,
    /// `at_u32` at `not_a_constant`.
    #[gff("at_u32", life = unexamined, absent = not_a_constant(7, why = "probe.md: not_a_constant on u32"))]
    pub at_u32: u32,
    /// `at_u64` at `not_a_constant`.
    #[gff("at_u64", life = unexamined, absent = not_a_constant(7, why = "probe.md: not_a_constant on u64"))]
    pub at_u64: u64,
    /// `at_i8` at `not_a_constant`.
    #[gff("at_i8", life = unexamined, absent = not_a_constant(-7, why = "probe.md: not_a_constant on i8"))]
    pub at_i8: i8,
    /// `at_i16` at `not_a_constant`.
    #[gff("at_i16", life = unexamined, absent = not_a_constant(-7, why = "probe.md: not_a_constant on i16"))]
    pub at_i16: i16,
    /// `at_i32` at `not_a_constant`.
    #[gff("at_i32", life = unexamined, absent = not_a_constant(-7, why = "probe.md: not_a_constant on i32"))]
    pub at_i32: i32,
    /// `at_f32` at `not_a_constant`.
    #[gff("at_f32", life = unexamined, absent = not_a_constant(0.5, why = "probe.md: not_a_constant on f32"))]
    pub at_f32: f32,
    /// `at_bool` at `not_a_constant`.
    #[gff("at_bool", life = unexamined, absent = not_a_constant(true, why = "probe.md: not_a_constant on bool"))]
    pub at_bool: bool,
    /// `at_locstring` at `not_a_constant`.
    #[gff("at_locstring", life = unexamined, absent = not_a_constant(why = "probe.md: not_a_constant on GffLocalizedString"))]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `not_a_constant`.
    #[gff("at_binary", life = unexamined, absent = not_a_constant(b"\x01\x02", why = "probe.md: not_a_constant on Vec<u8>"))]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `not_a_constant`.
    #[gff("at_vector3", life = unexamined, absent = not_a_constant([1.0, 2.0, 3.0], why = "probe.md: not_a_constant on [f32; 3]"))]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `not_a_constant`.
    #[gff("at_vector4", life = unexamined, absent = not_a_constant([1.0, 2.0, 3.0, 4.0], why = "probe.md: not_a_constant on [f32; 4]"))]
    pub at_vector4: [f32; 4],
}

/// Every declared type, carried at `undefined`.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeUndefined {
    /// `at_text` at `undefined`.
    #[gff("at_text", life = unexamined, absent = undefined("d", why = "probe.md: undefined on String"))]
    pub at_text: String,
    /// `at_resref` at `undefined`.
    #[gff("at_resref", life = unexamined, absent = undefined("d", why = "probe.md: undefined on ResRef"))]
    pub at_resref: ResRef,
    /// `at_u8` at `undefined`.
    #[gff("at_u8", life = unexamined, absent = undefined(7, why = "probe.md: undefined on u8"))]
    pub at_u8: u8,
    /// `at_u16` at `undefined`.
    #[gff("at_u16", life = unexamined, absent = undefined(7, why = "probe.md: undefined on u16"))]
    pub at_u16: u16,
    /// `at_u32` at `undefined`.
    #[gff("at_u32", life = unexamined, absent = undefined(7, why = "probe.md: undefined on u32"))]
    pub at_u32: u32,
    /// `at_u64` at `undefined`.
    #[gff("at_u64", life = unexamined, absent = undefined(7, why = "probe.md: undefined on u64"))]
    pub at_u64: u64,
    /// `at_i8` at `undefined`.
    #[gff("at_i8", life = unexamined, absent = undefined(-7, why = "probe.md: undefined on i8"))]
    pub at_i8: i8,
    /// `at_i16` at `undefined`.
    #[gff("at_i16", life = unexamined, absent = undefined(-7, why = "probe.md: undefined on i16"))]
    pub at_i16: i16,
    /// `at_i32` at `undefined`.
    #[gff("at_i32", life = unexamined, absent = undefined(-7, why = "probe.md: undefined on i32"))]
    pub at_i32: i32,
    /// `at_f32` at `undefined`.
    #[gff("at_f32", life = unexamined, absent = undefined(0.5, why = "probe.md: undefined on f32"))]
    pub at_f32: f32,
    /// `at_bool` at `undefined`.
    #[gff("at_bool", life = unexamined, absent = undefined(true, why = "probe.md: undefined on bool"))]
    pub at_bool: bool,
    /// `at_locstring` at `undefined`.
    #[gff("at_locstring", life = unexamined, absent = undefined(why = "probe.md: undefined on GffLocalizedString"))]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `undefined`.
    #[gff("at_binary", life = unexamined, absent = undefined(b"\x01\x02", why = "probe.md: undefined on Vec<u8>"))]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `undefined`.
    #[gff("at_vector3", life = unexamined, absent = undefined([1.0, 2.0, 3.0], why = "probe.md: undefined on [f32; 3]"))]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `undefined`.
    #[gff("at_vector4", life = unexamined, absent = undefined([1.0, 2.0, 3.0, 4.0], why = "probe.md: undefined on [f32; 4]"))]
    pub at_vector4: [f32; 4],
}

/// Every declared type, carried at `unanswered`.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeUnanswered {
    /// `at_text` at `unanswered`.
    #[gff("at_text", life = unexamined, absent = unanswered("d", why = "probe.md: unanswered on String"))]
    pub at_text: String,
    /// `at_resref` at `unanswered`.
    #[gff("at_resref", life = unexamined, absent = unanswered("d", why = "probe.md: unanswered on ResRef"))]
    pub at_resref: ResRef,
    /// `at_u8` at `unanswered`.
    #[gff("at_u8", life = unexamined, absent = unanswered(7, why = "probe.md: unanswered on u8"))]
    pub at_u8: u8,
    /// `at_u16` at `unanswered`.
    #[gff("at_u16", life = unexamined, absent = unanswered(7, why = "probe.md: unanswered on u16"))]
    pub at_u16: u16,
    /// `at_u32` at `unanswered`.
    #[gff("at_u32", life = unexamined, absent = unanswered(7, why = "probe.md: unanswered on u32"))]
    pub at_u32: u32,
    /// `at_u64` at `unanswered`.
    #[gff("at_u64", life = unexamined, absent = unanswered(7, why = "probe.md: unanswered on u64"))]
    pub at_u64: u64,
    /// `at_i8` at `unanswered`.
    #[gff("at_i8", life = unexamined, absent = unanswered(-7, why = "probe.md: unanswered on i8"))]
    pub at_i8: i8,
    /// `at_i16` at `unanswered`.
    #[gff("at_i16", life = unexamined, absent = unanswered(-7, why = "probe.md: unanswered on i16"))]
    pub at_i16: i16,
    /// `at_i32` at `unanswered`.
    #[gff("at_i32", life = unexamined, absent = unanswered(-7, why = "probe.md: unanswered on i32"))]
    pub at_i32: i32,
    /// `at_f32` at `unanswered`.
    #[gff("at_f32", life = unexamined, absent = unanswered(0.5, why = "probe.md: unanswered on f32"))]
    pub at_f32: f32,
    /// `at_bool` at `unanswered`.
    #[gff("at_bool", life = unexamined, absent = unanswered(true, why = "probe.md: unanswered on bool"))]
    pub at_bool: bool,
    /// `at_locstring` at `unanswered`.
    #[gff("at_locstring", life = unexamined, absent = unanswered(why = "probe.md: unanswered on GffLocalizedString"))]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `unanswered`.
    #[gff("at_binary", life = unexamined, absent = unanswered(b"\x01\x02", why = "probe.md: unanswered on Vec<u8>"))]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `unanswered`.
    #[gff("at_vector3", life = unexamined, absent = unanswered([1.0, 2.0, 3.0], why = "probe.md: unanswered on [f32; 3]"))]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `unanswered`.
    #[gff("at_vector4", life = unexamined, absent = unanswered([1.0, 2.0, 3.0, 4.0], why = "probe.md: unanswered on [f32; 4]"))]
    pub at_vector4: [f32; 4],
}

/// Every declared type, carried at `unexamined`.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeUnexamined {
    /// `at_text` at `unexamined`.
    #[gff("at_text", life = unexamined, absent = unexamined("d"))]
    pub at_text: String,
    /// `at_resref` at `unexamined`.
    #[gff("at_resref", life = unexamined, absent = unexamined("d"))]
    pub at_resref: ResRef,
    /// `at_u8` at `unexamined`.
    #[gff("at_u8", life = unexamined, absent = unexamined(7))]
    pub at_u8: u8,
    /// `at_u16` at `unexamined`.
    #[gff("at_u16", life = unexamined, absent = unexamined(7))]
    pub at_u16: u16,
    /// `at_u32` at `unexamined`.
    #[gff("at_u32", life = unexamined, absent = unexamined(7))]
    pub at_u32: u32,
    /// `at_u64` at `unexamined`.
    #[gff("at_u64", life = unexamined, absent = unexamined(7))]
    pub at_u64: u64,
    /// `at_i8` at `unexamined`.
    #[gff("at_i8", life = unexamined, absent = unexamined(-7))]
    pub at_i8: i8,
    /// `at_i16` at `unexamined`.
    #[gff("at_i16", life = unexamined, absent = unexamined(-7))]
    pub at_i16: i16,
    /// `at_i32` at `unexamined`.
    #[gff("at_i32", life = unexamined, absent = unexamined(-7))]
    pub at_i32: i32,
    /// `at_f32` at `unexamined`.
    #[gff("at_f32", life = unexamined, absent = unexamined(0.5))]
    pub at_f32: f32,
    /// `at_bool` at `unexamined`.
    #[gff("at_bool", life = unexamined, absent = unexamined(true))]
    pub at_bool: bool,
    /// `at_locstring` at `unexamined`.
    #[gff("at_locstring", life = unexamined, absent = unexamined())]
    pub at_locstring: GffLocalizedString,
    /// `at_binary` at `unexamined`.
    #[gff("at_binary", life = unexamined, absent = unexamined(b"\x01\x02"))]
    pub at_binary: Vec<u8>,
    /// `at_vector3` at `unexamined`.
    #[gff("at_vector3", life = unexamined, absent = unexamined([1.0, 2.0, 3.0]))]
    pub at_vector3: [f32; 3],
    /// `at_vector4` at `unexamined`.
    #[gff("at_vector4", life = unexamined, absent = unexamined([1.0, 2.0, 3.0, 4.0]))]
    pub at_vector4: [f32; 4],
}

/// One row per declared type: its label, and the value a writer must emit.
const TYPES: &[(&str, GffType)] = &[
    ("at_text", GffType::String),
    ("at_resref", GffType::ResRef),
    ("at_u8", GffType::UInt8),
    ("at_u16", GffType::UInt16),
    ("at_u32", GffType::UInt32),
    ("at_u64", GffType::UInt64),
    ("at_i8", GffType::Int8),
    ("at_i16", GffType::Int16),
    ("at_i32", GffType::Int32),
    ("at_f32", GffType::Single),
    ("at_bool", GffType::UInt8),
    ("at_locstring", GffType::LocalizedString),
    ("at_binary", GffType::Binary),
    ("at_vector3", GffType::Vector3),
    ("at_vector4", GffType::Vector4),
];

/// Every struct the matrix declares, by the kind it carries.
const KIND_SCHEMAS: &[(&str, &[FieldSchema])] = &[
    ("stamped", ProbeStamped::DECLARED_SCHEMA),
    ("constructed", ProbeConstructed::DECLARED_SCHEMA),
    ("not_a_constant", ProbeNotAConstant::DECLARED_SCHEMA),
    ("undefined", ProbeUndefined::DECLARED_SCHEMA),
    ("unanswered", ProbeUnanswered::DECLARED_SCHEMA),
    ("unexamined", ProbeUnexamined::DECLARED_SCHEMA),
];

/// A child type, standing in for a nested struct and for a list element.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeChild {
    /// The one field a child needs to prove the plumbing reaches it.
    #[gff("ChildValue", life = unexamined, absent = stamped(3, why = "probe.md: the child's own default"))]
    pub value: u8,
}

/// The two container shapes, and one child type carried at two struct ids.
///
/// The second id is the case the old construct got wrong: `Equip_ItemList`'s
/// element id is the equip slot while `ItemList`'s is never read, so the
/// holder has to declare it and the child type cannot own it.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct ProbeShapes {
    /// A nested struct.
    #[gff("Nested", life = unexamined, absent = not_a_constant(why = "probe.md: a nested struct is absent or present"), element_id = 4)]
    pub nested: Option<ProbeChild>,
    /// A list, whose elements are the same type at a different id.
    #[gff("Listed", life = unexamined, absent = not_a_constant(why = "probe.md: an absent list reads as empty"), element_id = 9)]
    pub listed: Vec<ProbeChild>,
    /// An optional scalar: the absence is the value, not a default.
    #[gff("OptByte", life = unexamined, absent = not_a_constant(1, why = "probe.md: filled from a table, not a literal"))]
    pub opt_byte: Option<u8>,
    /// An optional flag, which the file holds as a byte.
    #[gff("OptFlag", life = unexamined, absent = not_a_constant(true, why = "probe.md: filled from a table, not a literal"))]
    pub opt_flag: Option<bool>,
    /// An optional string, which is not `Copy` and so pins the binding.
    #[gff("OptText", life = unexamined, absent = not_a_constant("x", why = "probe.md: filled from a table, not a literal"))]
    pub opt_text: Option<String>,
}

/// Every clause that is optional, and every liveness spelling.
#[derive(Debug, Clone, PartialEq, GffView)]
#[gff(schema_only("OnlyInSchema", shape = UInt8, life = unexamined, absent = not_a_constant(why = "probe.md: recorded, not modelled")))]
#[gff(schema_only("OnlyStamped", shape = UInt32, life = unexamined, absent = stamped(0, why = "probe.md: recorded with the value it lands on")))]
pub struct ProbeClauses {
    /// Live, with its finding.
    #[gff("Live", life = live("probe.md: the engine reads it"), absent = stamped(0, why = "probe.md: a literal"))]
    pub live: u8,
    /// Read but never written back.
    #[gff("ReadOnlyDead", life = read_only_dead("probe.md: nothing reads it"), absent = stamped(0, why = "probe.md: a literal"))]
    pub read_only_dead: u8,
    /// Written but never read back.
    #[gff("WriteOnlyDead", life = write_only_dead("probe.md: written, never read"), absent = stamped(0, why = "probe.md: a literal"))]
    pub write_only_dead: u8,
    /// Required, and range-constrained.
    #[gff("Bounded", life = unexamined, absent = stamped(0, why = "probe.md: a literal"), required, constraint = int(0, 10))]
    pub bounded: u8,
    /// Float-constrained.
    #[gff("Ranged", life = unexamined, absent = stamped(0.0, why = "probe.md: a literal"), constraint = float(0.0, 1.0))]
    pub ranged: f32,
    /// Omitted once it equals the value the engine would have substituted.
    #[gff("Omitted", life = unexamined, absent = stamped(5, why = "probe.md: a literal"), omit = audited_constant(2))]
    pub omitted: u8,
    /// A flag the file holds as a `WORD`, the one case a type does not
    /// settle the encoding.
    #[gff("WideFlag", life = unexamined, absent = stamped(false, why = "probe.md: a literal"), encoding = u16)]
    pub wide_flag: bool,
    /// A hand-written codec, whose schema entry is still declared here.
    #[gff("HandWritten", life = unexamined, absent = not_a_constant(why = "probe.md: resolved from a sibling"), manual(UInt8), default = 42)]
    pub hand_written: u8,
    /// Not a GFF field at all: a second slice of a label another member
    /// carries, so it has nothing of its own to declare.
    #[gff(skip, default = 5)]
    pub skipped: u8,
    /// The same, taking the type's own default.
    #[gff(skip)]
    pub skipped_plain: bool,
}

/// Walks a schema, calling `visit` on every entry and counting arrivals.
fn walk(entries: &'static [FieldSchema], visit: &mut impl FnMut(&'static FieldSchema)) -> usize {
    let mut seen = 0;
    for entry in entries {
        seen += 1;
        visit(entry);
        if let Some(children) = entry.children {
            seen += walk(children, visit);
        }
    }
    seen
}

#[test]
fn the_matrix_reaches_every_type_at_every_kind() {
    // Arrival first. Every assertion below is over this set, and a green
    // result over an empty one is the failure this catches.
    for (kind, schema) in KIND_SCHEMAS {
        let labels: Vec<&str> = schema.iter().map(|entry| entry.label).collect();
        assert_eq!(
            labels.len(),
            TYPES.len(),
            "{kind} declares {} entries for {} types",
            labels.len(),
            TYPES.len()
        );
        for (label, _) in TYPES {
            assert!(labels.contains(label), "{kind} never carries {label}");
        }
    }
}

#[test]
fn every_entry_records_the_type_the_writer_emits() {
    // The check the round trip cannot make. `get_i16` accepts an `Int32`, so
    // a writer emitting the wrong encoding round-trips green; only the
    // declared `expected_type` catches it.
    let mut written = GffStruct::new(-1);
    populated_stamped().write_declared_fields(&mut written);
    for entry in ProbeStamped::DECLARED_SCHEMA {
        let field = written
            .field(entry.label)
            .unwrap_or_else(|| panic!("{} was not written at all", entry.label));
        assert_eq!(
            gff_value_type(field),
            entry.expected_type,
            "{} is written as {:?} but its entry declares {:?}",
            entry.label,
            gff_value_type(field),
            entry.expected_type
        );
    }
    for (label, expected) in TYPES {
        let entry = ProbeStamped::DECLARED_SCHEMA
            .iter()
            .find(|e| e.label == *label)
            .expect("the matrix declares it");
        assert_eq!(entry.expected_type, *expected, "{label}");
    }
}

fn populated_stamped() -> ProbeStamped {
    ProbeStamped {
        at_text: "live".to_string(),
        at_resref: ResRef::new("live").expect("valid"),
        at_u8: 11,
        at_u16: 11,
        at_u32: 11,
        at_u64: 11,
        at_i8: -11,
        at_i16: -11,
        at_i32: -11,
        at_f32: 1.5,
        at_bool: false,
        at_locstring: GffLocalizedString::new(StrRef::from_raw(9)),
        at_binary: vec![9, 9],
        at_vector3: [4.0, 5.0, 6.0],
        at_vector4: [4.0, 5.0, 6.0, 7.0],
    }
}

#[test]
fn every_type_survives_a_round_trip() {
    let original = populated_stamped();
    let mut written = GffStruct::new(-1);
    original.write_declared_fields(&mut written);
    assert_eq!(ProbeStamped::read_declared_fields(&written), original);
}

#[test]
fn the_default_is_what_reading_an_empty_struct_gives() {
    // The declared absent-value drives both, so this goes vacuous only if
    // one of them stops being generated.
    let empty = GffStruct::new(-1);
    assert_eq!(
        ProbeStamped::read_declared_fields(&empty),
        ProbeStamped::default()
    );
    assert_eq!(
        ProbeShapes::read_declared_fields(&empty),
        ProbeShapes::default()
    );
    assert_eq!(
        ProbeClauses::read_declared_fields(&empty),
        ProbeClauses::default()
    );
}

#[test]
fn one_literal_reaches_the_schema_the_reader_and_the_default() {
    let entry = ProbeStamped::DECLARED_SCHEMA
        .iter()
        .find(|e| e.label == "at_u8")
        .expect("declared");
    assert_eq!(entry.absent.value(), Some(DefaultValue::UInt8(7)));
    assert_eq!(ProbeStamped::default().at_u8, 7);
    assert_eq!(
        ProbeStamped::read_declared_fields(&GffStruct::new(-1)).at_u8,
        7
    );
}

#[test]
fn a_valueless_finding_still_records_what_the_reader_substitutes() {
    for (kind, schema) in KIND_SCHEMAS {
        if *kind == "stamped" || *kind == "constructed" {
            continue;
        }
        let entry = schema
            .iter()
            .find(|e| e.label == "at_u8")
            .expect("declared");
        assert_eq!(
            entry.absent.substitute(),
            Some(DefaultValue::UInt8(7)),
            "{kind} declares a reader, so it derives a value"
        );
        assert_eq!(entry.absent.value(), None, "{kind} has no engine value");
    }
}

#[test]
fn nothing_without_a_generated_reader_claims_a_substitute() {
    // The rule is a property of the grammar rather than a check: an `Option`
    // field, a hand-written field and a schema-only label have no reader
    // between them, so none of the three can carry an invented value.
    let optional = ProbeShapes::DECLARED_SCHEMA
        .iter()
        .find(|e| e.label == "OptByte")
        .expect("declared");
    assert_eq!(optional.absent.substitute(), None);
    assert!(matches!(
        optional.absent,
        AbsentDefault::NotAConstant(_, ReaderSubstitute::NotDerived)
    ));

    let manual = ProbeClauses::DECLARED_SCHEMA
        .iter()
        .find(|e| e.label == "HandWritten")
        .expect("declared");
    assert_eq!(manual.absent.substitute(), None);

    let only = ProbeClauses::DECLARED_SCHEMA
        .iter()
        .find(|e| e.label == "OnlyInSchema")
        .expect("declared");
    assert_eq!(only.absent.substitute(), None);
}

#[test]
fn an_option_preserves_absence_through_a_round_trip() {
    let empty = GffStruct::new(-1);
    let read = ProbeShapes::read_declared_fields(&empty);
    assert_eq!(read.opt_byte, None);
    assert_eq!(read.opt_flag, None);
    assert_eq!(read.opt_text, None);

    let mut written = GffStruct::new(-1);
    read.write_declared_fields(&mut written);
    assert!(
        written.field("OptByte").is_none(),
        "an absent option must not reappear"
    );
    assert!(
        written.field("OptText").is_none(),
        "an absent option must not reappear"
    );

    let present = ProbeShapes {
        opt_byte: Some(2),
        opt_flag: Some(true),
        opt_text: Some("here".to_string()),
        ..ProbeShapes::default()
    };
    let mut written = GffStruct::new(-1);
    present.write_declared_fields(&mut written);
    assert_eq!(ProbeShapes::read_declared_fields(&written), present);
}

#[test]
fn a_child_carries_the_id_its_holder_declares() {
    let value = ProbeShapes {
        nested: Some(ProbeChild { value: 1 }),
        listed: vec![ProbeChild { value: 2 }, ProbeChild { value: 3 }],
        ..ProbeShapes::default()
    };
    let mut written = GffStruct::new(-1);
    value.write_declared_fields(&mut written);

    let Some(GffValue::Struct(nested)) = written.field("Nested") else {
        panic!("the nested struct was not written")
    };
    assert_eq!(nested.struct_id, 4, "the holder declares the nested id");

    let Some(GffValue::List(items)) = written.field("Listed") else {
        panic!("the list was not written")
    };
    assert_eq!(items.len(), 2);
    for element in items {
        assert_eq!(element.struct_id, 9, "one child type, a second id");
    }
    assert_eq!(ProbeShapes::read_declared_fields(&written), value);
}

#[test]
fn a_child_entry_carries_the_child_types_own_schema() {
    for label in ["Nested", "Listed"] {
        let entry = ProbeShapes::DECLARED_SCHEMA
            .iter()
            .find(|e| e.label == label)
            .expect("declared");
        let children = entry
            .children
            .expect("a container names its element schema");
        assert_eq!(children.len(), ProbeChild::DECLARED_SCHEMA.len());
        assert_eq!(children[0].label, "ChildValue");
    }
}

#[test]
fn every_liveness_spelling_reaches_the_entry() {
    let of = |label: &str| {
        ProbeClauses::DECLARED_SCHEMA
            .iter()
            .find(|e| e.label == label)
            .expect("declared")
            .life
    };
    assert!(matches!(of("Live"), FieldLife::Live(_)));
    assert!(matches!(of("ReadOnlyDead"), FieldLife::ReadOnlyDead(_)));
    assert!(matches!(of("WriteOnlyDead"), FieldLife::WriteOnlyDead(_)));
    assert!(matches!(of("Bounded"), FieldLife::Unexamined));
}

#[test]
fn the_optional_clauses_are_optional_and_reach_the_entry() {
    let of = |label: &str| {
        ProbeClauses::DECLARED_SCHEMA
            .iter()
            .find(|e| e.label == label)
            .expect("declared")
    };
    let bounded = of("Bounded");
    assert!(bounded.required);
    assert_eq!(bounded.constraint, Some(FieldConstraint::RangeInt(0, 10)));
    assert_eq!(
        of("Ranged").constraint,
        Some(FieldConstraint::RangeFloat(0.0, 1.0))
    );

    let plain = of("Live");
    assert!(!plain.required, "a clause nobody wrote stays off");
    assert_eq!(plain.constraint, None);
    assert!(plain.omit_at_default.is_none());

    let omitted = of("Omitted").omit_at_default.expect("declared");
    assert_eq!(omitted.files, 2);
}

#[test]
fn a_field_is_omitted_only_at_its_declared_default() {
    let mut at_default = GffStruct::new(-1);
    ProbeClauses::default().write_declared_fields(&mut at_default);
    assert!(
        at_default.field("Omitted").is_none(),
        "the opt-in stops it at the engine's own value"
    );
    assert!(
        at_default.field("Live").is_some(),
        "a field with no opt-in is written whatever it holds"
    );

    let mut moved = GffStruct::new(-1);
    ProbeClauses {
        omitted: 6,
        ..ProbeClauses::default()
    }
    .write_declared_fields(&mut moved);
    assert_eq!(moved.field("Omitted"), Some(&GffValue::UInt8(6)));
}

#[test]
fn the_wide_flag_is_written_at_the_encoding_it_declares() {
    // The one case the declared Rust type does not settle: a `bool` the file
    // holds as a `WORD`.
    let entry = ProbeClauses::DECLARED_SCHEMA
        .iter()
        .find(|e| e.label == "WideFlag")
        .expect("declared");
    assert_eq!(entry.expected_type, GffType::UInt16);

    let mut written = GffStruct::new(-1);
    ProbeClauses {
        wide_flag: true,
        ..ProbeClauses::default()
    }
    .write_declared_fields(&mut written);
    assert_eq!(written.field("WideFlag"), Some(&GffValue::UInt16(1)));
}

#[test]
fn a_hand_written_field_is_neither_read_nor_written_by_the_derive() {
    let mut carrying = GffStruct::new(-1);
    upsert_field(&mut carrying, gff_label!("HandWritten"), GffValue::UInt8(7));
    assert_eq!(
        ProbeClauses::read_declared_fields(&carrying).hand_written,
        42,
        "the generated reader leaves it at its declared seed"
    );

    let mut written = GffStruct::new(-1);
    ProbeClauses {
        hand_written: 7,
        ..ProbeClauses::default()
    }
    .write_declared_fields(&mut written);
    assert!(written.field("HandWritten").is_none());
}

#[test]
fn a_skipped_member_is_seeded_and_never_touches_the_container() {
    // It is in the struct and in `Default`, and nowhere else. Without the
    // seed assertion this would pass against a derive that dropped the
    // member's declared default on the floor.
    assert_eq!(ProbeClauses::default().skipped, 5);
    assert!(!ProbeClauses::default().skipped_plain);

    let mut carrying = GffStruct::new(-1);
    upsert_field(&mut carrying, gff_label!("skipped"), GffValue::UInt8(9));
    assert_eq!(
        ProbeClauses::read_declared_fields(&carrying).skipped,
        5,
        "a skipped member is not read, even from a label sharing its name"
    );

    let mut written = GffStruct::new(-1);
    ProbeClauses {
        skipped: 9,
        ..ProbeClauses::default()
    }
    .write_declared_fields(&mut written);
    assert!(written.field("skipped").is_none());

    let labels: Vec<&str> = ProbeClauses::DECLARED_SCHEMA
        .iter()
        .map(|e| e.label)
        .collect();
    assert!(
        !labels.iter().any(|l| l.contains("skipped")),
        "a skipped member has no schema entry"
    );
}

#[test]
fn a_schema_only_label_is_recorded_and_not_modelled() {
    let labels: Vec<&str> = ProbeClauses::DECLARED_SCHEMA
        .iter()
        .map(|e| e.label)
        .collect();
    assert!(labels.contains(&"OnlyInSchema"));
    assert!(labels.contains(&"OnlyStamped"));

    let stamped = ProbeClauses::DECLARED_SCHEMA
        .iter()
        .find(|e| e.label == "OnlyStamped")
        .expect("declared");
    assert_eq!(stamped.absent.value(), Some(DefaultValue::UInt32(0)));
    assert!(matches!(stamped.absent, AbsentDefault::Stamped(..)));

    let mut written = GffStruct::new(-1);
    ProbeClauses::default().write_declared_fields(&mut written);
    assert!(written.field("OnlyInSchema").is_none(), "nothing models it");
}

#[test]
fn the_whole_probe_walk_reaches_something() {
    let mut labels = Vec::new();
    let mut seen = 0;
    for (_, schema) in KIND_SCHEMAS {
        seen += walk(schema, &mut |entry| labels.push(entry.label));
    }
    seen += walk(ProbeShapes::DECLARED_SCHEMA, &mut |entry| {
        labels.push(entry.label)
    });
    seen += walk(ProbeClauses::DECLARED_SCHEMA, &mut |entry| {
        labels.push(entry.label)
    });
    assert_eq!(seen, labels.len());
    assert!(
        seen > TYPES.len() * KIND_SCHEMAS.len(),
        "the walk reached too little"
    );
}
