//! BWM ASCII reader implementation.
//!
//! This module provides a line-based parser for the KotOR ASCII walkmesh format,
//! mirroring the logic of the game's `LoadMeshText` function.

use std::io::{BufRead, Cursor, Read};
use std::str::FromStr;

use super::{Bwm, BwmAabbNode, BwmFace, BwmType, BwmTypeCode, BwmVec3, SurfaceMaterial};

/// Errors specific to ASCII BWM parsing.
#[derive(Debug, thiserror::Error)]
pub enum BwmAsciiError {
    /// I/O error.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Parse error (float/int conversion).
    #[error("parse error: {0}")]
    Parse(String),
    /// Structure error (missing keywords, invalid counts).
    #[error("structure error: {0}")]
    Structure(String),
    /// Invalid data (indices out of bounds, etc).
    #[error("invalid data: {0}")]
    InvalidData(String),
}

/// Reads an ASCII BWM from a reader.
///
/// # Errors
///
/// [`BwmAsciiError::Io`] when the reader fails, [`BwmAsciiError::Parse`] for a
/// number that will not parse, and [`BwmAsciiError::Structure`] when the
/// blocks the file declares do not describe a walkmesh.
pub fn read_bwm_ascii<R: Read>(reader: &mut R) -> Result<Bwm, BwmAsciiError> {
    let mut buffer = Vec::new();
    reader.read_to_end(&mut buffer)?;
    let cursor = Cursor::new(buffer);

    // Use a Peekable iterator to handle nested parsing (e.g. verts/faces counts)
    let mut lines = cursor
        .lines()
        .map(|l| l.map_err(BwmAsciiError::Io))
        .peekable();

    let mut bwm = Bwm::new();
    bwm.walkmesh_type = BwmTypeCode::from(BwmType::PlaceableOrDoor); // Default

    let mut in_aabb_node = false;
    let mut vertices = Vec::new();
    let mut faces_raw = Vec::new(); // (v1, v2, v3, adj1, adj2, adj3, adj4, mat)
    let mut aabb_nodes = Vec::new();

    // Loop through lines
    while let Some(line_res) = lines.next() {
        let line = line_res?;
        let trimmed = line.trim_start();

        if trimmed.is_empty() {
            continue;
        }

        // Block Structure

        if trimmed.starts_with("node") {
            if trimmed.contains("aabb") {
                in_aabb_node = true;
            }
            continue;
        }

        if trimmed.starts_with("endnode") {
            in_aabb_node = false;
            continue;
        }

        if !in_aabb_node {
            continue;
        }

        // Fields

        if trimmed.starts_with("position") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 4 {
                bwm.position = parse_vec3(&parts[1..4])?;
            }
        } else if trimmed.starts_with("orientation") {
            // Orientation is parsed for compatibility but not stored in the binary BWM model.
        } else if trimmed.starts_with("verts") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 2 {
                let count: usize = parts[1]
                    .parse()
                    .map_err(|e| BwmAsciiError::Parse(format!("vertex count: {}", e)))?;
                for _ in 0..count {
                    if let Some(v_line_res) = lines.next() {
                        let v_line = v_line_res?;
                        let v_parts: Vec<&str> = v_line.split_whitespace().collect();
                        if v_parts.len() >= 3 {
                            vertices.push(parse_vec3(&v_parts[0..3])?);
                        }
                    } else {
                        return Err(BwmAsciiError::Structure("unexpected EOF in verts".into()));
                    }
                }
            }
        } else if trimmed.starts_with("faces") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 2 {
                let count: usize = parts[1]
                    .parse()
                    .map_err(|e| BwmAsciiError::Parse(format!("face count: {}", e)))?;
                for _ in 0..count {
                    if let Some(f_line_res) = lines.next() {
                        let f_line = f_line_res?;
                        let f_parts: Vec<&str> = f_line.split_whitespace().collect();
                        if f_parts.len() >= 8 {
                            let v1: u32 = f_parts[0]
                                .parse()
                                .map_err(|_| BwmAsciiError::Parse("face v1".into()))?;
                            let v2: u32 = f_parts[1]
                                .parse()
                                .map_err(|_| BwmAsciiError::Parse("face v2".into()))?;
                            let v3: u32 = f_parts[2]
                                .parse()
                                .map_err(|_| BwmAsciiError::Parse("face v3".into()))?;

                            // Adjacency indices are skipped as they are not stored in BwmFace.
                            let mat: u32 = f_parts[7]
                                .parse()
                                .map_err(|_| BwmAsciiError::Parse("face mat".into()))?;

                            faces_raw.push((v1, v2, v3, mat));
                        }
                    } else {
                        return Err(BwmAsciiError::Structure("unexpected EOF in faces".into()));
                    }
                }
            }
        } else if let Some(stripped) = trimmed.strip_prefix("aabb") {
            // Check if the `aabb` keyword line also contains the first data entry.
            let remainder = stripped.trim();
            if !remainder.is_empty() {
                if let Ok(node) = parse_aabb_node(remainder) {
                    aabb_nodes.push(node);
                }
            }

            // Consume subsequent lines until a keyword or the end of the block
            loop {
                let should_break = if let Some(Ok(next_line)) = lines.peek() {
                    let next_trimmed = next_line.trim_start();
                    next_trimmed.starts_with("node")
                        || next_trimmed.starts_with("endnode")
                        || next_trimmed.starts_with("position")
                        || next_trimmed.starts_with("orientation")
                        || next_trimmed.starts_with("verts")
                        || next_trimmed.starts_with("faces")
                } else {
                    true // EOF or error
                };

                if should_break {
                    break;
                }

                // Consume line
                if let Some(line_res) = lines.next() {
                    let line = line_res?;
                    let trimmed = line.trim_start();
                    if trimmed.is_empty() {
                        continue;
                    }

                    if let Ok(node) = parse_aabb_node(trimmed) {
                        aabb_nodes.push(node);
                    }
                }
            }
        }
    }

    // Post-Processing
    bwm.vertices = vertices;

    // Sort faces: Walkable first, Unwalkable second.
    // The game engine requires walkable faces to appear first in the list.
    // `adjacency_count` in the binary header corresponds to the number of walkable faces.
    // Unwalkable faces follow and do not have adjacency table entries.
    let mut walkable = Vec::new();
    let mut unwalkable = Vec::new();

    for (v1, v2, v3, mat_id) in faces_raw {
        let (normal, planar_distance) = match (
            bwm.vertices
                .get(usize::try_from(v1).expect("vertex index fits in usize"))
                .copied(),
            bwm.vertices
                .get(usize::try_from(v2).expect("vertex index fits in usize"))
                .copied(),
            bwm.vertices
                .get(usize::try_from(v3).expect("vertex index fits in usize"))
                .copied(),
        ) {
            (Some(a), Some(b), Some(c)) => face_normal_and_distance(a, b, c),
            _ => (BwmVec3::new(0.0, 0.0, 1.0), 0.0),
        };
        let face = BwmFace {
            vertex_indices: [v1, v2, v3],
            material_id: mat_id,
            normal,
            planar_distance,
        };

        let is_walkable = SurfaceMaterial::try_from(mat_id)
            .map(|m| m.is_walkable())
            .unwrap_or(true); // Default to walkable if unknown ID

        if is_walkable {
            walkable.push(face);
        } else {
            unwalkable.push(face);
        }
    }

    // Combine faces (walkable then unwalkable).
    bwm.faces = walkable;
    let walkable_count = bwm.faces.len();
    bwm.faces.extend(unwalkable);

    // Populate default adjacencies for walkable faces.
    // ASCII input does not provide reliable adjacency data; populate with default (no neighbors) for now.
    for _ in 0..walkable_count {
        bwm.adjacencies.push(super::BwmAdjacency {
            edge_refs: [-1, -1, -1],
        });
    }

    // AABB Nodes
    for (min, max, face_idx) in aabb_nodes {
        bwm.aabb_nodes.push(BwmAabbNode {
            bb_min: min,
            bb_max: max,
            face_index: u32::try_from(face_idx).expect("AABB face index is non-negative"),
            unknown: 4,
            split_axis: 0,
            left_child: 0xFFFFFFFF,
            right_child: 0xFFFFFFFF,
        });
    }

    if !bwm.aabb_nodes.is_empty() {
        bwm.walkmesh_type = BwmTypeCode::from(BwmType::AreaModel);
    }

    Ok(bwm)
}

/// Computes the unit normal and planar distance for a triangle, matching the
/// values the binary BWM format stores for each face.
fn face_normal_and_distance(a: BwmVec3, b: BwmVec3, c: BwmVec3) -> (BwmVec3, f32) {
    let ab = BwmVec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
    let ac = BwmVec3::new(c.x - a.x, c.y - a.y, c.z - a.z);
    let nx = ab.y * ac.z - ab.z * ac.y;
    let ny = ab.z * ac.x - ab.x * ac.z;
    let nz = ab.x * ac.y - ab.y * ac.x;
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    if len > 0.0 {
        let n = BwmVec3::new(nx / len, ny / len, nz / len);
        let d = n.x * a.x + n.y * a.y + n.z * a.z;
        (n, d)
    } else {
        // Degenerate triangle: fall back to up-facing normal.
        (BwmVec3::new(0.0, 0.0, 1.0), 0.0)
    }
}

fn parse_vec3(parts: &[&str]) -> Result<BwmVec3, BwmAsciiError> {
    let x = f32::from_str(parts[0]).map_err(|_| BwmAsciiError::Parse("x".into()))?;
    let y = f32::from_str(parts[1]).map_err(|_| BwmAsciiError::Parse("y".into()))?;
    let z = f32::from_str(parts[2]).map_err(|_| BwmAsciiError::Parse("z".into()))?;
    Ok(BwmVec3::new(x, y, z))
}

fn parse_aabb_node(line: &str) -> Result<(BwmVec3, BwmVec3, i32), BwmAsciiError> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 7 {
        return Err(BwmAsciiError::Parse("aabb fields".into()));
    }
    let min = parse_vec3(&parts[0..3])?;
    let max = parse_vec3(&parts[3..6])?;
    let face: i32 = parts[6]
        .parse()
        .map_err(|_| BwmAsciiError::Parse("aabb face".into()))?;

    // Apply 0.01 epsilon expansion to bounding box, mirroring game engine behavior.
    let epsilon = 0.01;
    let bb_min = BwmVec3::new(min.x - epsilon, min.y - epsilon, min.z - epsilon);
    let bb_max = BwmVec3::new(max.x + epsilon, max.y + epsilon, max.z + epsilon);

    Ok((bb_min, bb_max, face))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bwm::ascii_writer::write_bwm_ascii;
    use std::io::Cursor;

    #[test]
    fn test_roundtrip_ascii() {
        let mut bwm = Bwm::new();
        bwm.walkmesh_type = BwmTypeCode::from(BwmType::AreaModel);
        bwm.vertices.push(BwmVec3::new(0.0, 0.0, 0.0));
        bwm.vertices.push(BwmVec3::new(10.0, 0.0, 0.0));
        bwm.vertices.push(BwmVec3::new(0.0, 10.0, 0.0));
        bwm.faces.push(BwmFace {
            vertex_indices: [0, 1, 2],
            material_id: 1, // Dirt (Walkable)
            normal: BwmVec3::new(0.0, 0.0, 1.0),
            planar_distance: 0.0,
        });

        let mut buffer = Vec::new();
        write_bwm_ascii(&mut buffer, &bwm).expect("write failed");

        let text = String::from_utf8(buffer.clone()).expect("utf8");
        println!("Generated ASCII:\n{}", text);

        let mut cursor = Cursor::new(buffer);
        let parsed = read_bwm_ascii(&mut cursor).expect("read failed");

        assert_eq!(parsed.vertices.len(), 3);
        assert_eq!(parsed.faces.len(), 1);
        assert_eq!(parsed.faces[0].material_id, 1);

        // Float comparison for vertices
        assert!((parsed.vertices[1].x - 10.0).abs() < 0.001);
    }
}
