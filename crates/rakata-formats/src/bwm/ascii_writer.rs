//! BWM ASCII writer implementation.
//!
//! This module provides an ASCII serializer for the KotOR walkmesh format,
//! compatible with the game's `LoadMeshText` parser.

use std::io::Write;

use super::ascii_reader::BwmAsciiError;
use super::{Bwm, BwmType};

/// Writes a BWM to an ASCII writer.
///
/// # Errors
///
/// [`BwmAsciiError::Io`] when the writer fails. The ASCII grammar has no
/// widths to overflow and the adjacency columns are written as `-1`
/// placeholders, so nothing in the walkmesh itself can be refused here.
pub fn write_bwm_ascii<W: Write>(writer: &mut W, bwm: &Bwm) -> Result<(), BwmAsciiError> {
    writeln!(writer, "node aabb")?;

    // Position
    writeln!(
        writer,
        "  position {} {} {}",
        bwm.position.x, bwm.position.y, bwm.position.z
    )?;

    // Identity, since the binary form carries no orientation to round-trip.
    writeln!(writer, "  orientation 0.0 0.0 0.0 1.0")?;

    // Vertices
    writeln!(writer, "  verts {}", bwm.vertices.len())?;
    for v in &bwm.vertices {
        writeln!(writer, "    {} {} {}", v.x, v.y, v.z)?;
    }

    // Faces
    writeln!(writer, "  faces {}", bwm.faces.len())?;
    for face in &bwm.faces {
        // Output format: v1 v2 v3 adj1 adj2 adj3 adj4 material
        // ASCII format requires 4 adjacency indices, but the engine recomputes
        // them, so `-1` placeholders go out instead.

        writeln!(
            writer,
            "    {} {} {} -1 -1 -1 -1 {}",
            face.vertex_indices[0],
            face.vertex_indices[1],
            face.vertex_indices[2],
            face.material_id
        )?;
    }

    // AABB
    // Only if AreaModel
    if bwm.walkmesh_type.known() == Some(BwmType::AreaModel) && !bwm.aabb_nodes.is_empty() {
        writeln!(writer, "  aabb")?;
        for node in &bwm.aabb_nodes {
            // Output only leaf nodes (containing faces) to the ASCII AABB list.
            // The game rebuilds the tree structure from these leaves on load.
            if node.face_index != 0xFFFFFFFF {
                // Write raw bounding box values. The game applies epsilon expansion on load.
                writeln!(
                    writer,
                    "    {} {} {} {} {} {} {}",
                    node.bb_min.x,
                    node.bb_min.y,
                    node.bb_min.z,
                    node.bb_max.x,
                    node.bb_max.y,
                    node.bb_max.z,
                    node.face_index
                )?;
            }
        }
    }

    writeln!(writer, "endnode")?;

    Ok(())
}
