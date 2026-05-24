//! MDL metric collection types and tree-walking helpers.

use std::collections::BTreeMap;

use rakata_formats::{Mdl, MdlAnimNode, MdlMesh, MdlNode, MdlNodeData};

// ---------------------------------------------------------------------------
// Vertex attribute statistics
// ---------------------------------------------------------------------------

/// Vertex attribute statistics for a single mesh node.
pub struct MeshVertexStats {
    pub vertex_count: u16,
    pub has_positions: bool,
    pub has_normals: bool,
    pub has_vertex_colors: bool,
    pub has_uv1: bool,
    pub has_uv2: bool,
    pub has_uv3: bool,
    pub has_uv4: bool,
    pub has_tangent_space: bool,
}

impl MeshVertexStats {
    pub fn from_mesh(mesh: &MdlMesh) -> Self {
        MeshVertexStats {
            vertex_count: mesh.vertex_count,
            has_positions: !mesh.positions.is_empty(),
            has_normals: !mesh.normals.is_empty(),
            has_vertex_colors: !mesh.vertex_colors.is_empty(),
            has_uv1: !mesh.uv1.is_empty(),
            has_uv2: !mesh.uv2.is_empty(),
            has_uv3: !mesh.uv3.is_empty(),
            has_uv4: !mesh.uv4.is_empty(),
            has_tangent_space: !mesh.tangent_space.is_empty(),
        }
    }

    /// Compute a vertex flags value from the populated attribute arrays.
    pub fn effective_flags(&self) -> u32 {
        let pairs: &[(bool, u32)] = &[
            (self.has_positions, 0x01),
            (self.has_uv1, 0x02),
            (self.has_uv2, 0x04),
            (self.has_uv3, 0x08),
            (self.has_uv4, 0x10),
            (self.has_normals, 0x20),
            (self.has_tangent_space, 0x80),
        ];
        pairs
            .iter()
            .filter(|(present, _)| *present)
            .fold(0u32, |acc, (_, bit)| acc | bit)
    }
}

/// Collect mesh vertex stats and node type counts from a node tree.
pub fn collect_mesh_stats(
    node: &MdlNode,
    stats: &mut Vec<MeshVertexStats>,
    node_type_counts: &mut BTreeMap<String, u32>,
) {
    count_node_types(node, node_type_counts);
    if let Some(mesh) = node.node_data.mesh() {
        stats.push(MeshVertexStats::from_mesh(mesh));
    }
    for child in &node.children {
        collect_mesh_stats(child, stats, node_type_counts);
    }
}

// ---------------------------------------------------------------------------
// MDL extra stats (size deltas, orphan controller data)
// ---------------------------------------------------------------------------

/// Aggregate statistics for MDL size and orphan controller data.
#[derive(Default)]
pub struct MdlExtraStats {
    /// Models where roundtrip MDL has the same size as original.
    pub mdl_size_exact: u32,
    /// Models where roundtrip MDL is shorter than original.
    pub mdl_size_shorter: u32,
    /// Models where roundtrip MDL is longer than original.
    pub mdl_size_longer: u32,
    /// Models where at least one node (geometry or animation) has orphan controller data.
    pub orphan_data_models: u32,
    /// Total orphan controller data floats across all models.
    pub orphan_data_total_floats: u64,
    /// Models where at least one animation node has orphan controller data.
    pub orphan_data_anim_models: u32,
    /// Total orphan controller data floats in animation nodes only.
    pub orphan_data_anim_floats: u64,
    /// Distribution of MDL size deltas (roundtrip - original) for non-zero deltas.
    pub mdl_size_delta_dist: BTreeMap<i64, u32>,
}

impl MdlExtraStats {
    /// Collect orphan controller data metrics from a parsed model.
    pub fn collect_orphan_stats(&mut self, mdl: &Mdl) {
        let (geo_floats, anim_floats) = count_orphan_floats(mdl);
        if geo_floats + anim_floats > 0 {
            self.orphan_data_models += 1;
            self.orphan_data_total_floats +=
                u64::try_from(geo_floats + anim_floats).expect("orphan float count fits in u64");
        }
        if anim_floats > 0 {
            self.orphan_data_anim_models += 1;
            self.orphan_data_anim_floats +=
                u64::try_from(anim_floats).expect("anim orphan float count fits in u64");
        }
    }

    /// Record MDL size delta from a roundtrip write.
    pub fn record_size_delta(&mut self, delta: i64) {
        if delta == 0 {
            self.mdl_size_exact += 1;
        } else if delta < 0 {
            self.mdl_size_shorter += 1;
            *self.mdl_size_delta_dist.entry(delta).or_insert(0) += 1;
        } else {
            self.mdl_size_longer += 1;
            *self.mdl_size_delta_dist.entry(delta).or_insert(0) += 1;
        }
    }

    /// Merges per-model `other` into `self`. Lets workers accumulate
    /// into a local `MdlExtraStats` and fold the result into the
    /// shared corpus stats serially.
    pub fn merge(&mut self, other: Self) {
        self.mdl_size_exact += other.mdl_size_exact;
        self.mdl_size_shorter += other.mdl_size_shorter;
        self.mdl_size_longer += other.mdl_size_longer;
        self.orphan_data_models += other.orphan_data_models;
        self.orphan_data_total_floats += other.orphan_data_total_floats;
        self.orphan_data_anim_models += other.orphan_data_anim_models;
        self.orphan_data_anim_floats += other.orphan_data_anim_floats;
        for (delta, count) in other.mdl_size_delta_dist {
            *self.mdl_size_delta_dist.entry(delta).or_insert(0) += count;
        }
    }
}

// ---------------------------------------------------------------------------
// Orphan controller data counting
// ---------------------------------------------------------------------------

/// Count total orphan controller data floats in geometry + animation trees.
fn count_orphan_floats(mdl: &Mdl) -> (usize, usize) {
    let geo = count_orphan_in_node(&mdl.root_node);
    let anim: usize = mdl
        .animations
        .iter()
        .map(|a| count_orphan_in_anim_node(&a.root_node))
        .sum();
    (geo, anim)
}

fn count_orphan_in_node(node: &MdlNode) -> usize {
    node.orphan_controller_data.len()
        + node
            .children
            .iter()
            .map(count_orphan_in_node)
            .sum::<usize>()
}

fn count_orphan_in_anim_node(node: &MdlAnimNode) -> usize {
    node.orphan_controller_data.len()
        + node
            .children
            .iter()
            .map(count_orphan_in_anim_node)
            .sum::<usize>()
}

// ---------------------------------------------------------------------------
// Node type counting and detection
// ---------------------------------------------------------------------------

/// Count occurrences of each node type in a tree.
pub fn count_node_types(node: &MdlNode, counts: &mut BTreeMap<String, u32>) {
    let type_name = match &node.node_data {
        MdlNodeData::Base => "Base",
        MdlNodeData::Light(_) => "Light",
        MdlNodeData::Emitter(_) => "Emitter",
        MdlNodeData::Camera(_) => "Camera",
        MdlNodeData::Reference(_) => "Reference",
        MdlNodeData::Mesh(_) => "Mesh",
        MdlNodeData::Skin(_) => "Skin",
        MdlNodeData::AnimMesh(_) => "AnimMesh",
        MdlNodeData::Dangly(_) => "Dangly",
        MdlNodeData::Aabb(_) => "Aabb",
        MdlNodeData::Saber(_) => "Saber",
    };
    *counts.entry(type_name.to_string()).or_insert(0) += 1;
    for child in &node.children {
        count_node_types(child, counts);
    }
}

/// Check whether any node in the tree is an AABB node.
pub fn has_aabb_node(node: &MdlNode) -> bool {
    if matches!(&node.node_data, MdlNodeData::Aabb(_)) {
        return true;
    }
    node.children.iter().any(has_aabb_node)
}

/// Tracks which node types have been seen in a tree walk.
#[derive(Default)]
pub struct NodeTypeCoverage {
    /// Trimesh (plain mesh) node.
    pub trimesh: bool,
    /// Skin (skeletal mesh) node.
    pub skin: bool,
    /// Dangly mesh node.
    pub dangly: bool,
    /// AABB (walkmesh) node.
    pub aabb: bool,
    /// Lightsaber blade node.
    pub saber: bool,
    /// Light source node.
    pub light: bool,
    /// Particle emitter node.
    pub emitter: bool,
    /// Reference (attached model) node.
    pub reference: bool,
    /// Animated mesh node.
    pub animmesh: bool,
}

impl NodeTypeCoverage {
    /// Walk a node tree and set flags for each node type found.
    pub fn collect(&mut self, node: &MdlNode) {
        match &node.node_data {
            MdlNodeData::Mesh(_) => self.trimesh = true,
            MdlNodeData::Skin(_) => self.skin = true,
            MdlNodeData::Dangly(_) => self.dangly = true,
            MdlNodeData::Aabb(_) => self.aabb = true,
            MdlNodeData::Saber(_) => self.saber = true,
            MdlNodeData::Light(_) => self.light = true,
            MdlNodeData::Emitter(_) => self.emitter = true,
            MdlNodeData::Reference(_) => self.reference = true,
            MdlNodeData::AnimMesh(_) => self.animmesh = true,
            MdlNodeData::Base | MdlNodeData::Camera(_) => {}
        }
        for child in &node.children {
            self.collect(child);
        }
    }

    /// Merges per-model `other` into `self` by OR'ing each flag.
    /// Lets workers collect coverage locally and fold across a
    /// parallel walk.
    pub fn merge(&mut self, other: Self) {
        self.trimesh |= other.trimesh;
        self.skin |= other.skin;
        self.dangly |= other.dangly;
        self.aabb |= other.aabb;
        self.saber |= other.saber;
        self.light |= other.light;
        self.emitter |= other.emitter;
        self.reference |= other.reference;
        self.animmesh |= other.animmesh;
    }
}
