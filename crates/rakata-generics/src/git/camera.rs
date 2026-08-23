//! Static camera entries in a GIT.

use rakata_formats::GffModel;
/// A static camera entry in the area.
///
/// `Position` is a GFF Vector3 and `Orientation` is a GFF Quaternion (Vector4).
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct GitCamera {
    /// Camera ID (`CameraID`).
    #[gff(CameraID, stamped = -1)]
    pub camera_id: i32,
    /// Position as GFF Vector3 (`Position`).
    #[gff(Position, stamped = [0.0, 0.0, 0.0])]
    pub position: [f32; 3],
    /// Orientation as GFF Quaternion (`Orientation`).
    #[gff(Orientation, stamped = [1.0, 0.0, 0.0, 0.0])]
    pub orientation: [f32; 4],
    /// Pitch angle (`Pitch`).
    #[gff(Pitch, stamped)]
    pub pitch: f32,
    /// Height offset (`Height`).
    #[gff(Height, stamped)]
    pub height: f32,
    /// Field of view (`FieldOfView`, engine default 55.0).
    #[gff(FieldOfView, stamped = 55.0)]
    pub field_of_view: f32,
    /// Microphone range (`MicRange`).
    #[gff(MicRange, stamped)]
    pub mic_range: f32,
}
