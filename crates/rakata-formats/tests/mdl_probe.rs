use rakata_formats::{read_mdl_from_bytes, MdlNode, MdlNodeData};

/// Reads a real game MDL extracted via `vanilla-inspector mdl-extract`.
/// Skipped unless the extracted files exist at /tmp/mdl_test/.
///
/// This validates our parser against actual vanilla K1 game data without
/// committing copyrighted assets to the repository.
#[test]
fn test_read_vanilla_c_dewback() {
    let mdl_path = "/tmp/mdl_test/c_dewback.mdl";
    let mdx_path = "/tmp/mdl_test/c_dewback.mdx";

    if !std::path::Path::new(mdl_path).exists() {
        eprintln!(
            "Skipping: {} not found (extract with: cargo run -p vanilla-inspector -- \
             mdl-extract <game-dir> c_dewback --output /tmp/mdl_test)",
            mdl_path
        );
        return;
    }

    let mdl_bytes = std::fs::read(mdl_path).expect("read mdl");
    let mdx_bytes = std::fs::read(mdx_path).ok();
    let mdx_ref = mdx_bytes.as_deref();

    let mdl = read_mdl_from_bytes(&mdl_bytes, mdx_ref).expect("parse c_dewback");

    // Model-level checks
    assert_eq!(mdl.root_node.name, "C_Dewback");
    assert_eq!(mdl.node_count, 102);
    assert_eq!(mdl.root_node.children.len(), 9);

    // Root is a Base node at origin with identity rotation
    assert!(matches!(mdl.root_node.node_data, MdlNodeData::Base));
    assert_eq!(mdl.root_node.position, [0.0, 0.0, 0.0]);
    // Binary format stores quaternion as (w, x, y, z) — so index 0 is w.
    // For identity quaternion, w=1.0 appears at rotation[0] after reading.
    // Note: our reader reads 4 floats starting at ROT_X as [x, y, z, w],
    // but the engine stores (w, x, y, z). This means our [0] = engine's w.
    let rot = &mdl.root_node.rotation;
    let quat_len_sq = rot[0] * rot[0] + rot[1] * rot[1] + rot[2] * rot[2] + rot[3] * rot[3];
    assert!(
        (quat_len_sq - 1.0).abs() < 0.01,
        "root quaternion should be unit length, got len^2={}",
        quat_len_sq
    );

    // Verify hierarchy — count all nodes recursively
    let total = count_nodes(&mdl.root_node);
    assert_eq!(total, 102, "recursive node count should match header");

    // Verify node type distribution — dewback has skin nodes for the body
    let mut skin_count = 0;
    let mut mesh_count = 0;
    let mut base_count = 0;
    visit_nodes(&mdl.root_node, &mut |node| match &node.node_data {
        MdlNodeData::Skin(_) => skin_count += 1,
        MdlNodeData::Mesh(_) => mesh_count += 1,
        MdlNodeData::Base => base_count += 1,
        _ => {}
    });
    assert!(skin_count > 0, "dewback should have skin nodes");
    assert!(base_count > 0, "dewback should have base (bone) nodes");

    // Verify mesh nodes have consistent data
    let mut meshes_with_faces = 0;
    visit_nodes(&mdl.root_node, &mut |node| {
        if let Some(mesh) = node.node_data.mesh() {
            if !mesh.faces.is_empty() {
                meshes_with_faces += 1;
                // Face indices should be within vertex range
                if mesh.vertex_count > 0 {
                    for face in &mesh.faces {
                        for &idx in face {
                            assert!(
                                idx < mesh.vertex_count,
                                "face index {} exceeds vertex count {} in '{}'",
                                idx,
                                mesh.vertex_count,
                                node.name
                            );
                        }
                    }
                }
            }
        }
    });
    assert!(
        meshes_with_faces > 0,
        "dewback should have meshes with face data"
    );

    // Verify controllers are valid
    visit_nodes(&mdl.root_node, &mut |node| {
        for ctrl in &node.controllers {
            assert!(
                !ctrl.keys.is_empty(),
                "controller {:?} on '{}' should have keys",
                ctrl.controller_type,
                node.name
            );
            for key in &ctrl.keys {
                assert!(
                    !key.values.is_empty(),
                    "key in controller {:?} on '{}' should have values",
                    ctrl.controller_type,
                    node.name
                );
                // Values should be finite (not NaN or infinity)
                for &v in &key.values {
                    assert!(
                        v.is_finite(),
                        "non-finite value {} in controller {:?} on '{}'",
                        v,
                        ctrl.controller_type,
                        node.name
                    );
                }
            }
        }
    });

    // Print summary for manual inspection
    eprintln!(
        "c_dewback: {} nodes (base={}, skin={}, mesh={}), parsed successfully",
        total, base_count, skin_count, mesh_count
    );
}

fn count_nodes(node: &MdlNode) -> u32 {
    1 + node.children.iter().map(count_nodes).sum::<u32>()
}

fn visit_nodes<F: FnMut(&MdlNode)>(node: &MdlNode, f: &mut F) {
    f(node);
    for child in &node.children {
        visit_nodes(child, f);
    }
}
