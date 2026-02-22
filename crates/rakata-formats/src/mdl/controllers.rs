//! MDL controller types and keyframe structures.

/// Known controller types.
///
/// Each variant maps to a property that can be animated via keyframes
/// attached to model nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, num_enum::TryFromPrimitive)]
#[repr(u32)]
pub enum MdlControllerType {
    /// Controls the position of the node.
    Position = 8,
    /// Controls the orientation (rotation) of the node.
    Orientation = 20,
    /// Controls the uniform scale of the node.
    Scale = 36,
    /// Controls the color of the node (e.g. for lights/emitters).
    Color = 76,
    /// Controls the alpha transparency end value.
    AlphaEnd = 80,
    /// Controls the alpha transparency start value.
    AlphaStart = 84,
    /// Controls the radius (Lights) or BirthRate (Emitters).
    RadiusBirthRate = 88,
    /// Controls the bounce coefficient.
    BounceCo = 92,
    /// Controls the shadow radius (Lights) or ColorEnd (Emitters).
    ShadowRadiusColorEnd = 96,
    /// Controls the vertical displacement.
    VerticalDisplacement = 100,
    /// Controls the color start value.
    ColorStart = 108,
    /// Controls the combination time.
    CombineTime = 120,
    /// Controls the drag coefficient.
    Drag = 124,
    /// Controls the frames per second.
    Fps = 128,
    /// Controls the end frame.
    FrameEnd = 132,
    /// Controls the start frame.
    FrameStart = 136,
    /// Controls the multiplier or gravity.
    MultiplierGrav = 140,
    /// Controls the life expectancy.
    LifeExp = 144,
    /// Controls the mass.
    Mass = 148,
    /// Controls the P2P Bezier 2 parameter.
    P2pBezier2 = 152,
    /// Controls the P2P Bezier 3 parameter.
    P2pBezier3 = 156,
    /// Controls the particle rotation.
    ParticleRot = 160,
    /// Controls the random velocity.
    RandVel = 164,
    /// Controls the start size.
    SizeStart = 168,
    /// Controls the end size.
    SizeEnd = 172,
    /// Controls the start size (Y-axis).
    SizeStartY = 176,
    /// Controls the end size (Y-axis).
    SizeEndY = 180,
    /// Controls the spread.
    Spread = 184,
    /// Controls the threshold.
    Threshold = 188,
}

/// A controller definition for a node.
///
/// Defines a set of animation keys that drive one property over time.
#[derive(Debug, Clone)]
pub struct MdlController {
    /// The type of property being controlled (Position, Orientation, etc.).
    pub controller_type: MdlControllerType,
    /// The animation keys (time + values).
    pub keys: Vec<MdlKey>,
}

/// A single animation keyframe.
#[derive(Debug, Clone)]
pub struct MdlKey {
    /// Time of the keyframe.
    pub time: f32,
    /// Values associated with this key (e.g., [x, y, z] for Position).
    pub values: Vec<f32>,
}
