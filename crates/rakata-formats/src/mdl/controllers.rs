//! MDL controller types and keyframe structures.

/// Controller type code identifying which property is animated.
///
/// Stored as a raw `u32` matching the on-disk binary format. Named constants
/// are provided for Ghidra-verified types; unknown codes are preserved
/// losslessly for roundtrip fidelity.
///
/// Controller type codes are node-type-specific — the same numeric value may
/// have different semantic meaning on different node types (e.g., Light vs
/// Emitter). The base node types (Position, Orientation, Scale) are shared
/// across all node types.
///
/// Base node controller codes verified via `MdlNode::InternalParseField`
/// (`0x00465560`). See `docs/notes/evidence_log.md` §Model Formats.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MdlControllerType(u32);

impl MdlControllerType {
    // --- Base node controllers (all node types) ---

    /// Position (3 floats: x, y, z). Code 8.
    pub const POSITION: Self = Self(8);
    /// Orientation quaternion (4 floats: x, y, z, angle). Code 20.
    pub const ORIENTATION: Self = Self(20);
    /// Uniform scale (1 float). Code 36.
    pub const SCALE: Self = Self(36);

    /// Creates a controller type from a raw type code.
    pub const fn from_raw(code: u32) -> Self {
        Self(code)
    }

    /// Returns the raw type code.
    #[must_use = "raw returns a computed value and has no side effects"]
    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl std::fmt::Debug for MdlControllerType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::POSITION => write!(f, "Position({})", self.0),
            Self::ORIENTATION => write!(f, "Orientation({})", self.0),
            Self::SCALE => write!(f, "Scale({})", self.0),
            _ => write!(f, "Unknown({})", self.0),
        }
    }
}

impl std::fmt::Display for MdlControllerType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::POSITION => f.write_str("Position"),
            Self::ORIENTATION => f.write_str("Orientation"),
            Self::SCALE => f.write_str("Scale"),
            _ => write!(f, "Unknown({})", self.0),
        }
    }
}

impl From<u32> for MdlControllerType {
    fn from(code: u32) -> Self {
        Self(code)
    }
}

impl From<MdlControllerType> for u32 {
    fn from(ct: MdlControllerType) -> u32 {
        ct.0
    }
}

/// Bezier flag bit in the raw column_count byte (bit 4).
///
/// When set, the actual value count per keyframe row is
/// `(raw_column_count & 0x0F) * 3` (control point triplets).
pub const CTRL_FLAG_BEZIER: u8 = 0x10;

/// A controller definition for a node.
///
/// Defines a set of animation keys that drive one property over time.
///
/// The binary `NewController` header is 16 bytes. Bytes +0x04..+0x05 and
/// +0x0D..+0x0F are preserved verbatim for roundtrip fidelity.
#[derive(Debug, Clone, PartialEq)]
pub struct MdlController {
    /// The type of property being controlled (Position, Orientation, etc.).
    pub controller_type: MdlControllerType,
    /// The animation keys (time + values).
    pub keys: Vec<MdlKey>,
    /// Raw column_count byte from controller key header +0x0C.
    ///
    /// The lower 4 bits encode the base column count. Bit 4 (0x10) is the
    /// Bezier flag -- when set, each row has 3x the base columns (control
    /// point triplets). Special case: ORIENTATION with raw value 2 means
    /// integral compressed quaternion (1 u32 per row, stored as f32 bits).
    ///
    /// Preserved for roundtrip fidelity; the reader decodes this to
    /// determine the actual value count per keyframe row.
    pub raw_column_count: u8,
    /// Unknown bytes from controller key header +0x04..+0x05.
    ///
    /// Preserved verbatim for roundtrip fidelity per the reserved field rule.
    /// Zero for newly constructed controllers.
    pub key_unknown_04: [u8; 2],
    /// Unknown bytes from controller key header +0x0D..+0x0F.
    ///
    /// Preserved verbatim for roundtrip fidelity per the reserved field rule.
    /// Zero for newly constructed controllers.
    pub key_unknown_0d: [u8; 3],
}

/// A single animation keyframe.
#[derive(Debug, Clone, PartialEq)]
pub struct MdlKey {
    /// Time of the keyframe.
    pub time: f32,
    /// Values associated with this key (e.g., [x, y, z] for Position).
    pub values: Vec<f32>,
}
