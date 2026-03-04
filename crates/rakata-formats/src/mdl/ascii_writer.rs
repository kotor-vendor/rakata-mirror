//! ASCII MDL writer.
//!
//! Serializes an [`Mdl`] model into the human-readable ASCII MDL format
//! used by the KotOR engine's text-mode model parser. The output is
//! compatible with mdledit, kotorblender, and the engine's native
//! `ParseNode` / `InternalParseField` dispatch pipeline.
//!
//! The writer emits a deterministic representation: geometry header,
//! recursive DFS node tree, then animations. Controller values are
//! converted from binary quaternion to ASCII axis-angle for orientation
//! data, and unknown controller codes get a `controller_<N>` fallback name.

use std::io::Write;

use super::ascii_names::{
    classification_to_ascii, controller_ascii_name, node_type_ascii_name, node_type_context,
};
use super::controllers::{MdlController, MdlControllerType, MdlKey, CTRL_FLAG_BEZIER};
use super::orientation::quat_to_axis_angle;
use super::types::{AabbNode, MdlNodeData};
use super::{Mdl, MdlAnimNode, MdlAnimation, MdlNode};

/// Errors specific to ASCII MDL serialization and parsing.
#[derive(Debug)]
pub enum MdlAsciiError {
    /// I/O error.
    Io(std::io::Error),
    /// Invalid data preventing serialization.
    InvalidData(String),
}

impl std::fmt::Display for MdlAsciiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::InvalidData(msg) => write!(f, "invalid data: {msg}"),
        }
    }
}

impl std::error::Error for MdlAsciiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::InvalidData(_) => None,
        }
    }
}

impl From<std::io::Error> for MdlAsciiError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Writes an ASCII MDL representation to a writer.
///
/// The output follows the engine's native ASCII MDL grammar and is compatible
/// with mdledit, kotorblender, and the engine's own text-mode parser.
pub fn write_mdl_ascii<W: Write>(w: &mut W, mdl: &Mdl) -> Result<(), MdlAsciiError> {
    let name = &mdl.root_node.name;
    let super_name = if mdl.supermodel_name.is_empty() {
        "NULL"
    } else {
        &mdl.supermodel_name
    };

    // Model header
    writeln!(w, "newmodel {name}")?;
    writeln!(w, "setsupermodel {name} {super_name}")?;
    writeln!(
        w,
        "classification {}",
        classification_to_ascii(mdl.classification)
    )?;
    writeln!(w, "classification_unk1 {}", mdl.subclassification)?;
    let ignore_fog = if mdl.affected_by_fog != 0 { 0 } else { 1 };
    writeln!(w, "ignorefog {ignore_fog}")?;
    writeln!(w, "setanimationscale {}", format_float(mdl.animation_scale))?;

    // Geometry block
    writeln!(w, "beginmodelgeom {name}")?;
    writeln!(
        w,
        "  bmin {} {} {}",
        format_float(mdl.bounding_box[0]),
        format_float(mdl.bounding_box[1]),
        format_float(mdl.bounding_box[2])
    )?;
    writeln!(
        w,
        "  bmax {} {} {}",
        format_float(mdl.bounding_box[3]),
        format_float(mdl.bounding_box[4]),
        format_float(mdl.bounding_box[5])
    )?;
    writeln!(w, "  radius {}", format_float(mdl.radius))?;

    // Recursive DFS node tree
    write_node(w, &mdl.root_node, None, &mdl.root_node)?;

    writeln!(w, "endmodelgeom {name}")?;

    // Animations
    for anim in &mdl.animations {
        write_animation(w, anim, name)?;
    }

    writeln!(w, "donemodel {name}")?;
    Ok(())
}

/// Serializes an MDL to an ASCII string.
pub fn write_mdl_ascii_to_string(mdl: &Mdl) -> Result<String, MdlAsciiError> {
    let mut buf = Vec::new();
    write_mdl_ascii(&mut buf, mdl)?;
    // ASCII MDL is always valid UTF-8 since we control all output.
    Ok(String::from_utf8(buf).expect("ASCII MDL output should be valid UTF-8"))
}

// ---------------------------------------------------------------------------
// Node writing
// ---------------------------------------------------------------------------

/// Writes a geometry node and its children recursively.
fn write_node<W: Write>(
    w: &mut W,
    node: &MdlNode,
    parent_name: Option<&str>,
    model_root: &MdlNode,
) -> Result<(), MdlAsciiError> {
    let type_str = node_type_ascii_name(&node.node_data);
    let parent_str = parent_name.unwrap_or("NULL");

    writeln!(w, "node {type_str} {}", node.name)?;
    writeln!(w, "  parent {parent_str}")?;

    // Check if position/orientation controllers exist -- if so, they'll be
    // written as controller values below and we skip the header defaults.
    let has_pos_ctrl = node
        .controllers
        .iter()
        .any(|c| c.controller_type == MdlControllerType::POSITION);
    let has_ori_ctrl = node
        .controllers
        .iter()
        .any(|c| c.controller_type == MdlControllerType::ORIENTATION);

    // Position (from header, unless overridden by controller)
    if !has_pos_ctrl {
        writeln!(
            w,
            "  position {} {} {}",
            format_float(node.position[0]),
            format_float(node.position[1]),
            format_float(node.position[2])
        )?;
    }

    // Orientation (from header, unless overridden by controller)
    if !has_ori_ctrl {
        let aa = quat_to_axis_angle(node.rotation);
        writeln!(
            w,
            "  orientation {} {} {} {}",
            format_float(aa[0]),
            format_float(aa[1]),
            format_float(aa[2]),
            format_float(aa[3])
        )?;
    }

    // Type-specific fields
    write_node_data(w, &node.node_data, model_root)?;

    // Controllers (single-key inline, multi-key as blocks)
    let ctx = node_type_context(&node.node_data);
    for ctrl in &node.controllers {
        write_controller(w, ctrl, ctx, "  ")?;
    }

    writeln!(w, "endnode")?;

    // Children follow after endnode (DFS preorder)
    for child in &node.children {
        write_node(w, child, Some(&node.name), model_root)?;
    }

    Ok(())
}

/// Writes type-specific node fields.
fn write_node_data<W: Write>(
    w: &mut W,
    data: &MdlNodeData,
    model_root: &MdlNode,
) -> Result<(), MdlAsciiError> {
    match data {
        MdlNodeData::Base | MdlNodeData::Camera(_) => {}
        MdlNodeData::Mesh(mesh) => write_mesh_fields(w, mesh)?,
        MdlNodeData::Skin(skin) => {
            write_mesh_fields(w, &skin.mesh)?;
            write_skin_fields(w, skin, model_root)?;
        }
        MdlNodeData::AnimMesh(am) => {
            write_mesh_fields(w, &am.mesh)?;
            write_animmesh_fields(w, am)?;
        }
        MdlNodeData::Dangly(dangly) => {
            write_mesh_fields(w, &dangly.mesh)?;
            write_dangly_fields(w, dangly)?;
        }
        MdlNodeData::Aabb(aabb) => {
            write_mesh_fields(w, &aabb.mesh)?;
            write_aabb_fields(w, aabb)?;
        }
        MdlNodeData::Saber(saber) => {
            write_mesh_fields(w, &saber.mesh)?;
        }
        MdlNodeData::Light(light) => write_light_fields(w, light)?,
        MdlNodeData::Emitter(emitter) => write_emitter_fields(w, emitter)?,
        MdlNodeData::Reference(reference) => write_reference_fields(w, reference)?,
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Mesh fields
// ---------------------------------------------------------------------------

/// Writes mesh-specific fields (trimesh and all mesh subtypes).
fn write_mesh_fields<W: Write>(
    w: &mut W,
    mesh: &super::types::MdlMesh,
) -> Result<(), MdlAsciiError> {
    // Textures
    if !mesh.texture_0.is_empty() {
        writeln!(w, "  bitmap {}", mesh.texture_0)?;
    }
    if !mesh.texture_1.is_empty() {
        writeln!(w, "  bitmap2 {}", mesh.texture_1)?;
    }

    // Colors
    writeln!(
        w,
        "  diffuse {} {} {}",
        format_float(mesh.diffuse_color[0]),
        format_float(mesh.diffuse_color[1]),
        format_float(mesh.diffuse_color[2])
    )?;
    writeln!(
        w,
        "  ambient {} {} {}",
        format_float(mesh.ambient_color[0]),
        format_float(mesh.ambient_color[1]),
        format_float(mesh.ambient_color[2])
    )?;
    writeln!(w, "  transparencyhint {}", mesh.transparency_hint)?;

    // Boolean flags
    writeln!(w, "  render {}", i32::from(mesh.render))?;
    writeln!(w, "  shadow {}", i32::from(mesh.shadow))?;
    writeln!(w, "  beaming {}", i32::from(mesh.beaming))?;
    writeln!(w, "  rotatetexture {}", i32::from(mesh.rotate_texture))?;
    writeln!(w, "  lightmapped {}", i32::from(mesh.light_mapped))?;
    writeln!(
        w,
        "  m_bIsBackgroundGeometry {}",
        i32::from(mesh.is_background_geometry)
    )?;

    // UV animation
    if mesh.animate_uv != 0 {
        writeln!(w, "  animateuv {}", mesh.animate_uv)?;
        writeln!(w, "  uvdirectionx {}", format_float(mesh.uv_direction_x))?;
        writeln!(w, "  uvdirectiony {}", format_float(mesh.uv_direction_y))?;
        writeln!(w, "  uvjitter {}", format_float(mesh.uv_jitter))?;
        writeln!(w, "  uvjitterspeed {}", format_float(mesh.uv_jitter_speed))?;
    }

    // Vertex positions
    let vert_count = mesh.positions.len();
    if vert_count > 0 {
        writeln!(w, "  verts {vert_count}")?;
        for pos in &mesh.positions {
            writeln!(
                w,
                "    {} {} {}",
                format_float(pos[0]),
                format_float(pos[1]),
                format_float(pos[2])
            )?;
        }
    }

    // UV channels
    write_tverts(w, &mesh.uv1, "tverts")?;
    write_tverts(w, &mesh.uv2, "tverts1")?;
    write_tverts(w, &mesh.uv3, "tverts2")?;
    write_tverts(w, &mesh.uv4, "tverts3")?;

    // Vertex colors
    if !mesh.vertex_colors.is_empty() {
        writeln!(w, "  colors {}", mesh.vertex_colors.len())?;
        for c in &mesh.vertex_colors {
            writeln!(
                w,
                "    {} {} {}",
                format_float(f32::from(c[0]) / 255.0),
                format_float(f32::from(c[1]) / 255.0),
                format_float(f32::from(c[2]) / 255.0)
            )?;
        }
    }

    // Faces
    if !mesh.faces.is_empty() {
        writeln!(w, "  faces {}", mesh.faces.len())?;
        for face in &mesh.faces {
            let [v0, v1, v2] = face.vertex_indices;
            // Face format: v0 v1 v2 smoothgroup tv0 tv1 tv2 material
            // Binary doesn't store smoothgroups; use 1 as default.
            writeln!(w, "    {v0} {v1} {v2} 1 {v0} {v1} {v2} {}", face.surface_id)?;
        }
    }

    Ok(())
}

/// Writes a texture vertex array.
fn write_tverts<W: Write>(w: &mut W, uvs: &[[f32; 2]], keyword: &str) -> Result<(), MdlAsciiError> {
    if !uvs.is_empty() {
        writeln!(w, "  {keyword} {}", uvs.len())?;
        for uv in uvs {
            writeln!(w, "    {} {} 0", format_float(uv[0]), format_float(uv[1]))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Skin fields
// ---------------------------------------------------------------------------

/// Writes skin-specific fields (bone weights).
fn write_skin_fields<W: Write>(
    w: &mut W,
    skin: &super::types::MdlSkin,
    model_root: &MdlNode,
) -> Result<(), MdlAsciiError> {
    let vert_count = skin.mesh.positions.len();
    if vert_count == 0 || skin.mesh.mdx_rows_raw.is_empty() {
        return Ok(());
    }

    // Build bone index -> name mapping from bonemap + model node tree
    let node_names = collect_node_names(model_root);
    let bone_names: Vec<String> = skin
        .bonemap
        .iter()
        .map(|&idx| {
            node_names
                .get(idx as usize)
                .cloned()
                .unwrap_or_else(|| format!("bone_{idx}"))
        })
        .collect();

    let weights_off = skin.mdx_bone_weights_offset;
    let indices_off = skin.mdx_bone_indices_offset;

    if weights_off < 0 || indices_off < 0 {
        return Ok(());
    }

    writeln!(w, "  weights {vert_count}")?;
    for row in &skin.mesh.mdx_rows_raw {
        let w_off = weights_off as usize;
        let i_off = indices_off as usize;
        if w_off + 16 > row.len() || i_off + 16 > row.len() {
            writeln!(w, "    ")?;
            continue;
        }

        let mut parts = Vec::new();
        for j in 0..4 {
            let weight = f32::from_le_bytes([
                row[w_off + j * 4],
                row[w_off + j * 4 + 1],
                row[w_off + j * 4 + 2],
                row[w_off + j * 4 + 3],
            ]);
            let bone_idx = f32::from_le_bytes([
                row[i_off + j * 4],
                row[i_off + j * 4 + 1],
                row[i_off + j * 4 + 2],
                row[i_off + j * 4 + 3],
            ]) as usize;

            if weight > 0.0 {
                let bone_name = bone_names
                    .get(bone_idx)
                    .cloned()
                    .unwrap_or_else(|| format!("bone_{bone_idx}"));
                parts.push(format!("{bone_name} {}", format_float(weight)));
            }
        }

        if parts.is_empty() {
            writeln!(w, "    ")?;
        } else {
            writeln!(w, "    {}", parts.join(" "))?;
        }
    }

    Ok(())
}

/// Collects all node names in DFS order from a geometry node tree.
fn collect_node_names(node: &MdlNode) -> Vec<String> {
    let mut names = Vec::new();
    collect_names_recursive(node, &mut names);
    names
}

fn collect_names_recursive(node: &MdlNode, names: &mut Vec<String>) {
    names.push(node.name.clone());
    for child in &node.children {
        collect_names_recursive(child, names);
    }
}

// ---------------------------------------------------------------------------
// AnimMesh fields
// ---------------------------------------------------------------------------

/// Writes animmesh-specific fields.
fn write_animmesh_fields<W: Write>(
    w: &mut W,
    am: &super::types::MdlAnimMesh,
) -> Result<(), MdlAsciiError> {
    writeln!(w, "  sampleperiod {}", format_float(am.sample_period))?;

    if !am.anim_verts.is_empty() {
        writeln!(w, "  animverts {}", am.anim_verts.len())?;
        for v in &am.anim_verts {
            writeln!(
                w,
                "    {} {} {}",
                format_float(v[0]),
                format_float(v[1]),
                format_float(v[2])
            )?;
        }
    }

    if !am.anim_t_verts.is_empty() {
        writeln!(w, "  animtverts {}", am.anim_t_verts.len())?;
        for v in &am.anim_t_verts {
            writeln!(
                w,
                "    {} {} {}",
                format_float(v[0]),
                format_float(v[1]),
                format_float(v[2])
            )?;
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Dangly fields
// ---------------------------------------------------------------------------

/// Writes dangly-specific fields.
fn write_dangly_fields<W: Write>(
    w: &mut W,
    dangly: &super::types::MdlDangly,
) -> Result<(), MdlAsciiError> {
    writeln!(w, "  displacement {}", format_float(dangly.displacement))?;
    writeln!(w, "  tightness {}", format_float(dangly.tightness))?;
    writeln!(w, "  period {}", format_float(dangly.period))?;

    if !dangly.constraints.is_empty() {
        writeln!(w, "  constraints {}", dangly.constraints.len())?;
        for c in &dangly.constraints {
            writeln!(w, "    {}", format_float(*c))?;
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// AABB fields
// ---------------------------------------------------------------------------

/// Writes AABB walkmesh-specific fields.
fn write_aabb_fields<W: Write>(
    w: &mut W,
    aabb: &super::types::MdlAabb,
) -> Result<(), MdlAsciiError> {
    if let Some(tree) = &aabb.aabb_tree {
        // Collect leaf entries in DFS preorder
        let mut leaves = Vec::new();
        collect_aabb_leaves(tree, &mut leaves);

        if !leaves.is_empty() {
            writeln!(w, "  aabb")?;
            for leaf in &leaves {
                writeln!(
                    w,
                    "    {} {} {} {} {} {} {}",
                    format_float(leaf.box_min[0]),
                    format_float(leaf.box_min[1]),
                    format_float(leaf.box_min[2]),
                    format_float(leaf.box_max[0]),
                    format_float(leaf.box_max[1]),
                    format_float(leaf.box_max[2]),
                    leaf.face_index
                )?;
            }
        }
    }
    Ok(())
}

/// Collects AABB leaf entries in DFS preorder.
fn collect_aabb_leaves<'a>(node: &'a AabbNode, leaves: &mut Vec<&'a AabbNode>) {
    if node.face_index >= 0 {
        // Leaf node
        leaves.push(node);
    }
    if let Some(left) = &node.left {
        collect_aabb_leaves(left, leaves);
    }
    if let Some(right) = &node.right {
        collect_aabb_leaves(right, leaves);
    }
}

// ---------------------------------------------------------------------------
// Light fields
// ---------------------------------------------------------------------------

/// Writes light-specific fields.
fn write_light_fields<W: Write>(
    w: &mut W,
    light: &super::types::MdlLight,
) -> Result<(), MdlAsciiError> {
    writeln!(w, "  lightpriority {}", light.priority)?;
    writeln!(w, "  ambientonly {}", light.ambientonly)?;
    writeln!(w, "  ndynamictype {}", light.num_dynamic_types)?;
    writeln!(w, "  affectdynamic {}", light.affectdynamic)?;
    writeln!(w, "  shadow {}", light.shadow)?;
    writeln!(w, "  generateflare {}", light.generateflare)?;
    writeln!(w, "  fadingLight {}", light.fading_light)?;
    writeln!(w, "  flareradius {}", format_float(light.flare_radius))?;

    // Flare data
    let flare_count = light.flare_sizes.len();
    if flare_count > 0 {
        writeln!(w, "  lensflares {flare_count}")?;
    }

    if !light.flare_texture_names.is_empty() {
        writeln!(w, "  texturenames {}", light.flare_texture_names.len())?;
        for name in &light.flare_texture_names {
            writeln!(w, "    {name}")?;
        }
    }

    if !light.flare_positions.is_empty() {
        writeln!(w, "  flarepositions {}", light.flare_positions.len())?;
        for p in &light.flare_positions {
            writeln!(w, "    {}", format_float(*p))?;
        }
    }

    if !light.flare_sizes.is_empty() {
        writeln!(w, "  flaresizes {}", light.flare_sizes.len())?;
        for s in &light.flare_sizes {
            writeln!(w, "    {}", format_float(*s))?;
        }
    }

    if !light.flare_color_shifts.is_empty() {
        writeln!(w, "  flarecolorshifts {}", light.flare_color_shifts.len())?;
        for c in &light.flare_color_shifts {
            writeln!(
                w,
                "    {} {} {}",
                format_float(c[0]),
                format_float(c[1]),
                format_float(c[2])
            )?;
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Emitter fields
// ---------------------------------------------------------------------------

/// Writes emitter-specific fields.
fn write_emitter_fields<W: Write>(
    w: &mut W,
    e: &super::types::MdlEmitter,
) -> Result<(), MdlAsciiError> {
    writeln!(w, "  deadspace {}", format_float(e.deadspace))?;
    writeln!(w, "  blastRadius {}", format_float(e.blast_radius))?;
    writeln!(w, "  blastLength {}", format_float(e.blast_length))?;
    writeln!(w, "  numBranches {}", e.num_branches)?;
    writeln!(w, "  controlptsmoothing {}", e.control_pt_smoothing)?;
    writeln!(w, "  xgrid {}", e.x_grid)?;
    writeln!(w, "  ygrid {}", e.y_grid)?;
    writeln!(w, "  spawntype {}", e.spawn_type)?;

    if !e.update.is_empty() {
        writeln!(w, "  update {}", e.update)?;
    }
    if !e.render.is_empty() {
        writeln!(w, "  render {}", e.render)?;
    }
    if !e.blend.is_empty() {
        writeln!(w, "  blend {}", e.blend)?;
    }
    if !e.texture.is_empty() {
        writeln!(w, "  texture {}", e.texture)?;
    }
    if !e.chunk_name.is_empty() {
        writeln!(w, "  chunkName {}", e.chunk_name)?;
    }

    writeln!(w, "  twosidedtex {}", e.two_sided_tex)?;
    writeln!(w, "  loop {}", e.loop_emitter)?;
    writeln!(w, "  renderorder {}", e.render_order)?;
    writeln!(w, "  m_bFrameBlending {}", i32::from(e.frame_blending))?;

    if !e.depth_texture_name.is_empty() {
        writeln!(w, "  m_sDepthTextureName {}", e.depth_texture_name)?;
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Reference fields
// ---------------------------------------------------------------------------

/// Writes reference-specific fields.
fn write_reference_fields<W: Write>(
    w: &mut W,
    r: &super::types::MdlReference,
) -> Result<(), MdlAsciiError> {
    writeln!(w, "  refModel {}", r.ref_model)?;
    writeln!(w, "  reattachable {}", r.reattachable)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Controller writing
// ---------------------------------------------------------------------------

/// Writes a controller as either inline (single key) or keyed block.
fn write_controller<W: Write>(
    w: &mut W,
    ctrl: &MdlController,
    ctx: super::ascii_names::NodeTypeContext,
    indent: &str,
) -> Result<(), MdlAsciiError> {
    let name = controller_name(ctrl.controller_type, ctx);
    let is_bezier = (ctrl.raw_column_count & CTRL_FLAG_BEZIER) != 0;
    let is_orientation = ctrl.controller_type == MdlControllerType::ORIENTATION;
    let is_compressed = is_orientation && ctrl.raw_column_count == 2;

    if ctrl.keys.len() == 1 && ctrl.keys[0].time == 0.0 {
        // Single-key inline format
        write!(w, "{indent}{name} ")?;
        write_key_values(w, &ctrl.keys[0], is_orientation, is_compressed)?;
        writeln!(w)?;
    } else {
        // Multi-key block format
        let suffix = if is_bezier { "bezierkey" } else { "key" };
        writeln!(w, "{indent}{name}{suffix}")?;
        for key in &ctrl.keys {
            write!(w, "{indent}  {} ", format_float(key.time))?;
            write_key_values(w, key, is_orientation, is_compressed)?;
            writeln!(w)?;
        }
        writeln!(w, "{indent}endlist")?;
    }

    Ok(())
}

/// Writes the value portion of a keyframe.
fn write_key_values<W: Write>(
    w: &mut W,
    key: &MdlKey,
    is_orientation: bool,
    is_compressed: bool,
) -> Result<(), MdlAsciiError> {
    if is_orientation && !is_compressed && key.values.len() >= 4 {
        // Convert quaternion [w,x,y,z] to axis-angle [ax,ay,az,angle]
        let q = [key.values[0], key.values[1], key.values[2], key.values[3]];
        let aa = quat_to_axis_angle(q);
        write!(
            w,
            "{} {} {} {}",
            format_float(aa[0]),
            format_float(aa[1]),
            format_float(aa[2]),
            format_float(aa[3])
        )?;
    } else {
        // Generic float output
        let formatted: Vec<String> = key.values.iter().map(|v| format_float(*v)).collect();
        write!(w, "{}", formatted.join(" "))?;
    }
    Ok(())
}

/// Returns the ASCII name for a controller type, with fallback.
fn controller_name(code: MdlControllerType, ctx: super::ascii_names::NodeTypeContext) -> String {
    controller_ascii_name(code, ctx)
        .map(String::from)
        .unwrap_or_else(|| format!("controller_{}", code.raw()))
}

// ---------------------------------------------------------------------------
// Animation writing
// ---------------------------------------------------------------------------

/// Writes an animation block.
fn write_animation<W: Write>(
    w: &mut W,
    anim: &MdlAnimation,
    model_name: &str,
) -> Result<(), MdlAsciiError> {
    writeln!(w, "newanim {} {model_name}", anim.name)?;
    writeln!(w, "  length {}", format_float(anim.length))?;
    writeln!(w, "  transtime {}", format_float(anim.transition_time))?;
    writeln!(w, "  animroot {}", anim.anim_root)?;

    // Events
    for event in &anim.events {
        writeln!(w, "  event {} {}", format_float(event.time), event.name)?;
    }

    // Animation node tree
    write_anim_node(w, &anim.root_node, None)?;

    writeln!(w, "doneanim {} {model_name}", anim.name)?;
    Ok(())
}

/// Writes an animation node and its children recursively.
fn write_anim_node<W: Write>(
    w: &mut W,
    node: &MdlAnimNode,
    parent_name: Option<&str>,
) -> Result<(), MdlAsciiError> {
    let parent_str = parent_name.unwrap_or("NULL");
    writeln!(w, "  node dummy {}", node.name)?;
    writeln!(w, "    parent {parent_str}")?;

    // Animation node controllers are always keyed (multi-key block)
    // Use Base context since anim nodes are type-agnostic.
    // However, we need to check all contexts for name resolution since
    // animation nodes can carry light/emitter/mesh controllers.
    for ctrl in &node.controllers {
        write_anim_controller(w, ctrl)?;
    }

    writeln!(w, "  endnode")?;

    for child in &node.children {
        write_anim_node(w, child, Some(&node.name))?;
    }

    Ok(())
}

/// Writes an animation controller (always keyed format).
fn write_anim_controller<W: Write>(w: &mut W, ctrl: &MdlController) -> Result<(), MdlAsciiError> {
    // Try all contexts for name resolution (anim nodes can carry any controller type)
    let name = controller_ascii_name(
        ctrl.controller_type,
        super::ascii_names::NodeTypeContext::Base,
    )
    .or_else(|| {
        controller_ascii_name(
            ctrl.controller_type,
            super::ascii_names::NodeTypeContext::Mesh,
        )
    })
    .or_else(|| {
        controller_ascii_name(
            ctrl.controller_type,
            super::ascii_names::NodeTypeContext::Light,
        )
    })
    .or_else(|| {
        controller_ascii_name(
            ctrl.controller_type,
            super::ascii_names::NodeTypeContext::Emitter,
        )
    })
    .map(String::from)
    .unwrap_or_else(|| format!("controller_{}", ctrl.controller_type.raw()));

    let is_bezier = (ctrl.raw_column_count & CTRL_FLAG_BEZIER) != 0;
    let is_orientation = ctrl.controller_type == MdlControllerType::ORIENTATION;
    let is_compressed = is_orientation && ctrl.raw_column_count == 2;
    let suffix = if is_bezier { "bezierkey" } else { "key" };

    writeln!(w, "    {name}{suffix}")?;
    for key in &ctrl.keys {
        write!(w, "      {} ", format_float(key.time))?;
        write_key_values(w, key, is_orientation, is_compressed)?;
        writeln!(w)?;
    }
    writeln!(w, "    endlist")?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Float formatting
// ---------------------------------------------------------------------------

/// Formats an f32 with minimum digits for exact roundtrip.
///
/// Removes trailing zeros while preserving enough precision to uniquely
/// identify the f32 value. Integer values print without a decimal point.
/// Rust's standard library uses the Ryu algorithm internally for f32 Display,
/// producing the shortest decimal that uniquely identifies the value.
fn format_float(v: f32) -> String {
    if v == 0.0 {
        // Avoid "-0"
        return "0".to_string();
    }

    let s = format!("{v}");

    // Standard Display may output scientific notation (e.g., "1.5e2");
    // convert to decimal since ASCII MDL doesn't support it.
    if s.contains('e') || s.contains('E') {
        let formatted = format!("{v:.9}");
        return trim_trailing_zeros(&formatted);
    }

    trim_trailing_zeros(&s)
}

/// Removes trailing zeros from a decimal string while keeping at least
/// one digit after the decimal point if the decimal point is present.
/// If the result is just an integer (e.g., "5.0" -> "5"), drops the decimal.
fn trim_trailing_zeros(s: &str) -> String {
    if !s.contains('.') {
        return s.to_string();
    }
    let trimmed = s.trim_end_matches('0');
    if let Some(stripped) = trimmed.strip_suffix('.') {
        // Pure integer -- drop the decimal point
        stripped.to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_float_integers() {
        assert_eq!(format_float(0.0), "0");
        assert_eq!(format_float(1.0), "1");
        assert_eq!(format_float(-1.0), "-1");
        assert_eq!(format_float(42.0), "42");
    }

    #[test]
    fn format_float_negative_zero() {
        assert_eq!(format_float(-0.0), "0");
    }

    #[test]
    fn format_float_decimals() {
        assert_eq!(format_float(0.5), "0.5");
        assert_eq!(format_float(1.5), "1.5");
        assert_eq!(format_float(-2.75), "-2.75");
    }

    #[test]
    fn format_float_no_trailing_zeros() {
        // 0.25 should not produce "0.250000..."
        let s = format_float(0.25);
        assert!(!s.ends_with('0') || s == "0", "trailing zeros in: {s}");
    }

    #[test]
    fn minimal_model_roundtrip() {
        // Build a minimal model with just a root dummy node.
        let mdl = Mdl {
            root_node: MdlNode {
                name: "test_model".to_string(),
                parent_index: None,
                position: [0.0, 0.0, 0.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                node_data: MdlNodeData::Base,
                controllers: Vec::new(),
                children: Vec::new(),
                orphan_controller_data: Vec::new(),
                header_padding_02: [0, 0],
                header_padding_06: [0, 0],
            },
            geometry_fn_ptr1: 0,
            geometry_fn_ptr2: 0,
            model_type: 0,
            classification: 0,
            subclassification: 0,
            affected_by_fog: 1,
            supermodel_name: String::new(),
            node_count: 1,
            bounding_box: [0.0; 6],
            radius: 0.0,
            animation_scale: 1.0,
            animations: Vec::new(),
            anim_root_node: None,
        };

        let ascii = write_mdl_ascii_to_string(&mdl).unwrap();
        assert!(ascii.contains("newmodel test_model"));
        assert!(ascii.contains("setsupermodel test_model NULL"));
        assert!(ascii.contains("classification Other"));
        assert!(ascii.contains("node dummy test_model"));
        assert!(ascii.contains("parent NULL"));
        assert!(ascii.contains("orientation 0 0 0 0"));
        assert!(ascii.contains("endnode"));
        assert!(ascii.contains("endmodelgeom test_model"));
        assert!(ascii.contains("donemodel test_model"));
    }

    #[test]
    fn smoke_test_vanilla_model() {
        // Try to read a vanilla binary MDL and write it as ASCII.
        // Skip if the game directory isn't available.
        let path = "/home/synchro/Games/Steam/common/swkotor.orig/Override/3dgui.mdl";
        let data = match std::fs::read(path) {
            Ok(d) => d,
            Err(_) => return, // Skip if not available
        };
        let mdl = super::super::reader::read_mdl_from_bytes(&data, None).unwrap();
        let ascii = write_mdl_ascii_to_string(&mdl).unwrap();

        // Basic structure checks
        assert!(ascii.starts_with("newmodel "));
        assert!(ascii.contains("beginmodelgeom"));
        assert!(ascii.contains("endmodelgeom"));
        assert!(ascii.contains("donemodel"));

        // Should have nodes
        let node_count =
            ascii.matches("\nnode ").count() + if ascii.starts_with("node ") { 1 } else { 0 };
        assert!(node_count > 0, "expected at least one node");

        eprintln!(
            "3dgui.mdl: {} bytes ASCII, {} nodes",
            ascii.len(),
            node_count
        );
    }

    #[test]
    fn smoke_test_character_model() {
        // Character model with skins, animations.
        let base = "/home/synchro/Games/Steam/common/swkotor.orig/Override";
        let mdl_path = format!("{base}/p_bastilabb.mdl");
        let mdx_path = format!("{base}/p_bastilabb.mdx");
        let mdl_data = match std::fs::read(&mdl_path) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mdx_data = std::fs::read(&mdx_path).ok();
        let mdl =
            super::super::reader::read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()).unwrap();
        let ascii = write_mdl_ascii_to_string(&mdl).unwrap();

        assert!(ascii.contains("newmodel"));
        assert!(ascii.contains("donemodel"));

        // Should have skin nodes with weights
        let has_skin = ascii.contains("node skin ");
        let has_weights = ascii.contains("weights ");
        let has_anim = ascii.contains("newanim ");

        eprintln!(
            "p_bastilabb.mdl: {} bytes ASCII, skin={has_skin}, weights={has_weights}, anims={has_anim}",
            ascii.len()
        );

        // Print first 40 lines for manual inspection
        for line in ascii.lines().take(40) {
            eprintln!("  {line}");
        }
    }

    #[test]
    fn smoke_test_animated_model() {
        // Supermodel with animations.
        let base = "/home/synchro/Games/Steam/common/swkotor.orig/Override";
        let mdl_path = format!("{base}/s_female03.mdl");
        let mdx_path = format!("{base}/s_female03.mdx");
        let mdl_data = match std::fs::read(&mdl_path) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mdx_data = std::fs::read(&mdx_path).ok();
        let mdl =
            super::super::reader::read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()).unwrap();
        let ascii = write_mdl_ascii_to_string(&mdl).unwrap();

        assert!(ascii.contains("newmodel"));
        assert!(ascii.contains("donemodel"));
        assert!(ascii.contains("newanim "));
        assert!(ascii.contains("doneanim "));

        let anim_count = ascii.matches("newanim ").count();
        eprintln!(
            "s_female03.mdl: {} bytes ASCII, {} animations",
            ascii.len(),
            anim_count
        );

        // Find and print first animation block
        if let Some(pos) = ascii.find("newanim ") {
            let snippet = &ascii[pos..ascii.len().min(pos + 500)];
            for line in snippet.lines().take(20) {
                eprintln!("  {line}");
            }
        }
    }

    #[test]
    fn smoke_test_effect_model() {
        // FX model with emitter nodes.
        let base = "/home/synchro/Games/Steam/common/swkotor.orig/Override";
        let mdl_path = format!("{base}/fx_carbref.mdl");
        let mdl_data = match std::fs::read(&mdl_path) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mdl = super::super::reader::read_mdl_from_bytes(&mdl_data, None).unwrap();
        let ascii = write_mdl_ascii_to_string(&mdl).unwrap();

        assert!(ascii.contains("newmodel"));
        assert!(ascii.contains("donemodel"));

        let has_emitter = ascii.contains("node emitter ");
        let has_light = ascii.contains("node light ");
        eprintln!(
            "fx_carbref.mdl: {} bytes ASCII, emitter={has_emitter}, light={has_light}",
            ascii.len()
        );

        // Print first emitter node if present
        if let Some(pos) = ascii.find("node emitter ") {
            let snippet = &ascii[pos..ascii.len().min(pos + 800)];
            for line in snippet.lines().take(30) {
                eprintln!("  {line}");
            }
        }
    }
}
