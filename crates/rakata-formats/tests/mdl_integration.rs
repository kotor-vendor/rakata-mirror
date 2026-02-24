use rakata_formats::{
    read_mdl_from_bytes, write_mdl_to_vec, write_mdl_with_mdx_to_vec, Mdl, MdlAabb, MdlAnimMesh,
    MdlCamera, MdlController, MdlControllerType, MdlDangly, MdlEmitter, MdlFace, MdlKey, MdlLight,
    MdlMesh, MdlNode, MdlNodeData, MdlReference, MdlSaber,
};

/// Builds a synthetic test model exercising hierarchy, mesh, skin, and controllers.
///
/// Structure:
/// ```text
/// test_model (Base, position controller)
/// ├── body_g (Mesh, 4 vertices, 2 faces, position+orientation controllers)
/// ├── skin_node (Skin, 3 vertices, 1 face)
/// └── dummy (Base, no controllers)
/// ```
fn create_test_model() -> Mdl {
    let body = MdlNode {
        name: "body_g".to_string(),
        parent_index: None,
        children: vec![],
        position: [1.0, 2.0, 3.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Mesh(MdlMesh {
            faces: vec![
                MdlFace {
                    vertex_indices: [0, 1, 2],
                    ..MdlFace::default()
                },
                MdlFace {
                    vertex_indices: [1, 2, 3],
                    ..MdlFace::default()
                },
            ],
            vertex_count: 4,
            render: true,
            shadow: true,
            ..MdlMesh::default()
        }),
        controllers: vec![
            MdlController {
                controller_type: MdlControllerType::POSITION,
                keys: vec![
                    MdlKey {
                        time: 0.0,
                        values: vec![1.0, 2.0, 3.0],
                    },
                    MdlKey {
                        time: 1.0,
                        values: vec![4.0, 5.0, 6.0],
                    },
                ],
                key_unknown_04: [0; 2],
                key_unknown_0d: [0; 3],
            },
            MdlController {
                controller_type: MdlControllerType::ORIENTATION,
                keys: vec![MdlKey {
                    time: 0.0,
                    values: vec![0.0, 0.0, 0.0, 1.0],
                }],
                key_unknown_04: [0; 2],
                key_unknown_0d: [0; 3],
            },
        ],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let skin_node = MdlNode {
        name: "skin_node".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Skin(rakata_formats::MdlSkin {
            mesh: MdlMesh {
                faces: vec![MdlFace {
                    vertex_indices: [0, 1, 2],
                    ..MdlFace::default()
                }],
                vertex_count: 3,
                render: true,
                ..MdlMesh::default()
            },
            // 2 bones: inverse bind rotations (identity quaternions)
            qbone_ref_inv: vec![
                [1.0, 0.0, 0.0, 0.0],     // bone 0: identity
                [0.707, 0.0, 0.707, 0.0], // bone 1: 90° around Y
            ],
            // 2 bones: inverse bind translations
            tbone_ref_inv: vec![
                [0.0, 0.0, 0.0], // bone 0: origin
                [1.0, 2.0, 0.0], // bone 1: offset
            ],
            // 2 bones: map local index → global skeleton node index
            bone_constant_indices: vec![5, 12],
            skin_header_raw: vec![],
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let dummy = MdlNode {
        name: "dummy".to_string(),
        parent_index: None,
        children: vec![],
        position: [10.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Base,
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let camera = MdlNode {
        name: "camera_1".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 10.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Camera(MdlCamera::new()),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let reference = MdlNode {
        name: "ref_1".to_string(),
        parent_index: None,
        children: vec![],
        position: [5.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Reference(MdlReference {
            ref_model: "fx_spark".to_string(),
            reattachable: 0,
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let light = MdlNode {
        name: "light_1".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 5.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Light(MdlLight {
            flareradius: 1.5,
            priority: 3,
            shadow: 0,
            ..MdlLight::default()
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let emitter = MdlNode {
        name: "emit_1".to_string(),
        parent_index: None,
        children: vec![],
        position: [2.0, 3.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Emitter(MdlEmitter {
            update: "Fountain".to_string(),
            render: "Normal".to_string(),
            blend: "Normal".to_string(),
            texture: "fxpa_smoke".to_string(),
            chunk_name: "".to_string(),
            blast_radius: 1.5,
            x_grid: 5,
            y_grid: 5,
            render_order: 1,
            ..MdlEmitter::default()
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let dangly = MdlNode {
        name: "hair_g".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 1.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Dangly(MdlDangly {
            mesh: MdlMesh {
                faces: vec![MdlFace {
                    vertex_indices: [0, 1, 2],
                    ..MdlFace::default()
                }],
                vertex_count: 3,
                render: true,
                ..MdlMesh::default()
            },
            constraints: vec![0.0, 0.5, 1.0],
            displacement: 0.25,
            tightness: 10.0,
            period: 1.5,
            dangly_header_raw: vec![],
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let anim_mesh = MdlNode {
        name: "anim_mesh_1".to_string(),
        parent_index: None,
        children: vec![],
        position: [3.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::AnimMesh(MdlAnimMesh {
            mesh: MdlMesh {
                faces: vec![MdlFace {
                    vertex_indices: [0, 1, 2],
                    ..MdlFace::default()
                }],
                vertex_count: 3,
                render: true,
                ..MdlMesh::default()
            },
            sample_period: 0.04, // ~25 fps
            anim_verts: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            anim_t_verts: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            anim_header_raw: vec![],
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let aabb_node = MdlNode {
        name: "aabb_walk".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Aabb(MdlAabb {
            mesh: MdlMesh {
                faces: vec![MdlFace {
                    vertex_indices: [0, 1, 2],
                    ..MdlFace::default()
                }],
                vertex_count: 3,
                ..MdlMesh::default()
            },
            aabb_header_raw: vec![],
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let saber_node = MdlNode {
        name: "saber_blade".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Saber(MdlSaber {
            mesh: MdlMesh {
                faces: vec![MdlFace {
                    vertex_indices: [0, 1, 2],
                    ..MdlFace::default()
                }],
                vertex_count: 3,
                render: true,
                ..MdlMesh::default()
            },
            saber_header_raw: vec![],
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let root = MdlNode {
        name: "test_model".to_string(),
        parent_index: None,
        children: vec![
            body, skin_node, dummy, camera, reference, light, emitter, dangly, anim_mesh,
            aabb_node, saber_node,
        ],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Base,
        controllers: vec![MdlController {
            controller_type: MdlControllerType::POSITION,
            keys: vec![MdlKey {
                time: 0.0,
                values: vec![0.0, 0.0, 0.0],
            }],
            key_unknown_04: [0; 2],
            key_unknown_0d: [0; 3],
        }],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    Mdl {
        root_node: root,
        supermodel_name: "NULL".to_string(),
        node_count: 12,
        classification: 0,
    }
}

/// Serialize the test model once and return the bytes for read-back tests.
fn create_test_bytes() -> Vec<u8> {
    write_mdl_to_vec(&create_test_model()).expect("Failed to serialize test model")
}

// ---------------------------------------------------------------------------
// Read tests
// ---------------------------------------------------------------------------

#[test]
fn test_read_synthetic_mdl() {
    let bytes = create_test_bytes();
    let mdl = read_mdl_from_bytes(&bytes, None).expect("Failed to parse synthetic MDL");

    // Root
    assert_eq!(mdl.root_node.name, "test_model");
    assert_eq!(mdl.node_count, 12);
    assert_eq!(mdl.root_node.children.len(), 11);
    assert_eq!(
        mdl.root_node.parent_index, None,
        "root should have no parent"
    );

    // Header fields
    assert_eq!(mdl.supermodel_name, "NULL");
    assert_eq!(mdl.classification, 0);

    // All direct children should have root (node_id 0) as parent
    for child in &mdl.root_node.children {
        assert_eq!(
            child.parent_index,
            Some(0),
            "child '{}' should have parent_index Some(0)",
            child.name
        );
    }

    // Hierarchy traversal — find body_g
    let body = get_node(&mdl.root_node, "body_g").expect("Could not find 'body_g' node");
    assert!(body.is_mesh(), "body_g should be a mesh node");

    let mesh = body.node_data.mesh().expect("body_g should have mesh data");
    assert_eq!(mesh.vertex_count, 4);
    assert_eq!(mesh.faces.len(), 2);
    assert_eq!(mesh.faces[0].vertex_indices, [0, 1, 2]);
    assert_eq!(mesh.faces[1].vertex_indices, [1, 2, 3]);

    // Controllers
    assert_eq!(body.controllers.len(), 2);
    assert_eq!(
        body.controllers[0].controller_type,
        MdlControllerType::POSITION
    );
    assert_eq!(body.controllers[0].keys.len(), 2);
    assert_eq!(body.controllers[0].keys[0].values, vec![1.0, 2.0, 3.0]);
    assert_eq!(body.controllers[0].keys[1].values, vec![4.0, 5.0, 6.0]);
    assert_eq!(
        body.controllers[1].controller_type,
        MdlControllerType::ORIENTATION
    );

    // Skin node
    let skin = get_node(&mdl.root_node, "skin_node").expect("Could not find 'skin_node'");
    assert!(skin.is_skin(), "skin_node should be a skin node");
    let skin_mesh = skin
        .node_data
        .mesh()
        .expect("skin_node should have mesh data");
    assert_eq!(skin_mesh.vertex_count, 3);
    assert_eq!(skin_mesh.faces.len(), 1);
    if let MdlNodeData::Skin(skin_data) = &skin.node_data {
        // Inverse bind rotations (2 bones)
        assert_eq!(skin_data.qbone_ref_inv.len(), 2);
        assert_eq!(skin_data.qbone_ref_inv[0], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(skin_data.qbone_ref_inv[1], [0.707, 0.0, 0.707, 0.0]);
        // Inverse bind translations (2 bones)
        assert_eq!(skin_data.tbone_ref_inv.len(), 2);
        assert_eq!(skin_data.tbone_ref_inv[0], [0.0, 0.0, 0.0]);
        assert_eq!(skin_data.tbone_ref_inv[1], [1.0, 2.0, 0.0]);
        // Bone constant indices
        assert_eq!(skin_data.bone_constant_indices, vec![5, 12]);
    } else {
        panic!("skin_node should have Skin node data");
    }

    // Dummy (base) node
    let dummy = get_node(&mdl.root_node, "dummy").expect("Could not find 'dummy'");
    assert!(!dummy.is_mesh(), "dummy should not be a mesh node");
    assert_eq!(dummy.position[0], 10.0);

    // Camera node (0 extra bytes)
    let cam = get_node(&mdl.root_node, "camera_1").expect("Could not find 'camera_1'");
    assert!(cam.is_camera(), "camera_1 should be a camera node");
    assert_eq!(cam.position[2], 10.0);

    // Reference node (36 extra bytes)
    let ref_node = get_node(&mdl.root_node, "ref_1").expect("Could not find 'ref_1'");
    assert!(ref_node.is_reference(), "ref_1 should be a reference node");
    assert_eq!(ref_node.position[0], 5.0);
    if let MdlNodeData::Reference(ref_data) = &ref_node.node_data {
        assert_eq!(ref_data.ref_model, "fx_spark");
        assert_eq!(ref_data.reattachable, 0);
    } else {
        panic!("ref_1 should have Reference node data");
    }

    // Light node (92 extra bytes)
    let light_node = get_node(&mdl.root_node, "light_1").expect("Could not find 'light_1'");
    assert!(light_node.is_light(), "light_1 should be a light node");
    assert_eq!(light_node.position[2], 5.0);
    if let MdlNodeData::Light(light_data) = &light_node.node_data {
        assert_eq!(light_data.flareradius, 1.5);
        assert_eq!(light_data.priority, 3);
        assert_eq!(light_data.num_dynamic_types, 1);
        assert_eq!(light_data.affectdynamic, 1);
        assert_eq!(light_data.shadow, 0);
        assert_eq!(light_data.ambientonly, 0);
        assert_eq!(light_data.generateflare, 0);
        assert_eq!(light_data.fading_light, 1);
    } else {
        panic!("light_1 should have Light node data");
    }

    // Emitter node (224 extra bytes)
    let emit_node = get_node(&mdl.root_node, "emit_1").expect("Could not find 'emit_1'");
    assert!(emit_node.is_emitter(), "emit_1 should be an emitter node");
    assert_eq!(emit_node.position[0], 2.0);
    if let MdlNodeData::Emitter(emitter_data) = &emit_node.node_data {
        assert_eq!(emitter_data.update, "Fountain");
        assert_eq!(emitter_data.render, "Normal");
        assert_eq!(emitter_data.blend, "Normal");
        assert_eq!(emitter_data.texture, "fxpa_smoke");
        assert_eq!(emitter_data.blast_radius, 1.5);
        assert_eq!(emitter_data.x_grid, 5);
        assert_eq!(emitter_data.y_grid, 5);
        assert_eq!(emitter_data.render_order, 1);
        assert!(!emitter_data.frame_blending);
    } else {
        panic!("emit_1 should have Emitter node data");
    }

    // Dangly node (28 extra bytes beyond TriMesh)
    let dangly_node = get_node(&mdl.root_node, "hair_g").expect("Could not find 'hair_g'");
    assert!(dangly_node.is_dangly(), "hair_g should be a dangly node");
    assert_eq!(dangly_node.position[2], 1.0);
    if let MdlNodeData::Dangly(dangly_data) = &dangly_node.node_data {
        assert_eq!(dangly_data.constraints.len(), 3);
        assert_eq!(dangly_data.constraints[0], 0.0);
        assert_eq!(dangly_data.constraints[1], 0.5);
        assert_eq!(dangly_data.constraints[2], 1.0);
        assert_eq!(dangly_data.displacement, 0.25);
        assert_eq!(dangly_data.tightness, 10.0);
        assert_eq!(dangly_data.period, 1.5);
        let mesh = dangly_data.mesh.vertex_count;
        assert_eq!(mesh, 3);
        assert_eq!(dangly_data.mesh.faces.len(), 1);
    } else {
        panic!("hair_g should have Dangly node data");
    }

    // AnimMesh node (56 extra bytes beyond TriMesh)
    let anim_node = get_node(&mdl.root_node, "anim_mesh_1").expect("Could not find 'anim_mesh_1'");
    assert!(anim_node.is_anim(), "anim_mesh_1 should be an anim node");
    assert_eq!(anim_node.position[0], 3.0);
    if let MdlNodeData::AnimMesh(anim_data) = &anim_node.node_data {
        assert_eq!(anim_data.sample_period, 0.04);
        assert_eq!(anim_data.anim_verts.len(), 3);
        assert_eq!(anim_data.anim_verts[0], [0.0, 0.0, 0.0]);
        assert_eq!(anim_data.anim_verts[1], [1.0, 0.0, 0.0]);
        assert_eq!(anim_data.anim_verts[2], [0.0, 1.0, 0.0]);
        assert_eq!(anim_data.anim_t_verts.len(), 2);
        assert_eq!(anim_data.anim_t_verts[0], [0.0, 0.0, 0.0]);
        assert_eq!(anim_data.anim_t_verts[1], [1.0, 0.0, 0.0]);
        assert_eq!(anim_data.mesh.vertex_count, 3);
        assert_eq!(anim_data.mesh.faces.len(), 1);
    } else {
        panic!("anim_mesh_1 should have AnimMesh node data");
    }

    // AABB node (4 extra bytes beyond TriMesh)
    let aabb_n = get_node(&mdl.root_node, "aabb_walk").expect("Could not find 'aabb_walk'");
    assert!(aabb_n.is_aabb(), "aabb_walk should be an AABB node");
    if let MdlNodeData::Aabb(aabb_data) = &aabb_n.node_data {
        assert_eq!(aabb_data.mesh.vertex_count, 3);
        assert_eq!(aabb_data.mesh.faces.len(), 1);
        assert!(!aabb_data.mesh.render);
        assert_eq!(aabb_data.aabb_header_raw.len(), 4);
    } else {
        panic!("aabb_walk should have Aabb node data");
    }

    // Saber node (20 extra bytes beyond TriMesh)
    let saber_n = get_node(&mdl.root_node, "saber_blade").expect("Could not find 'saber_blade'");
    assert!(saber_n.is_saber(), "saber_blade should be a saber node");
    if let MdlNodeData::Saber(saber_data) = &saber_n.node_data {
        assert_eq!(saber_data.mesh.vertex_count, 3);
        assert_eq!(saber_data.mesh.faces.len(), 1);
        assert!(saber_data.mesh.render);
        assert_eq!(saber_data.saber_header_raw.len(), 20);
    } else {
        panic!("saber_blade should have Saber node data");
    }
}

#[test]
fn test_read_mdl_rejects_truncated_file() {
    let bytes = vec![0u8; 10]; // Less than wrapper size
    let result = read_mdl_from_bytes(&bytes, None);
    assert!(
        result.is_err(),
        "Should reject truncated file (wrapper check)"
    );
}

#[test]
fn test_read_mdl_rejects_invalid_header_bounds() {
    // 12 byte wrapper + 1 byte header (truncated header)
    let bytes = vec![0u8; 13];
    let result = read_mdl_from_bytes(&bytes, None);
    assert!(result.is_err(), "Should reject truncated header");
}

// ---------------------------------------------------------------------------
// Roundtrip tests
// ---------------------------------------------------------------------------

#[test]
fn test_roundtrip_synthetic_model() -> Result<(), Box<dyn std::error::Error>> {
    let original = create_test_model();
    let bytes = write_mdl_to_vec(&original)?;
    let re_read = read_mdl_from_bytes(&bytes, None)?;

    // Structural integrity
    assert_eq!(re_read.node_count, original.node_count);
    assert_eq!(re_read.root_node.name, original.root_node.name);
    assert_eq!(
        re_read.root_node.children.len(),
        original.root_node.children.len()
    );

    // Verify body_g mesh roundtrip
    let orig_body = get_node(&original.root_node, "body_g").unwrap();
    let new_body = get_node(&re_read.root_node, "body_g").unwrap();

    assert_eq!(new_body.position, orig_body.position);

    let orig_mesh = orig_body.node_data.mesh().unwrap();
    let new_mesh = new_body.node_data.mesh().unwrap();
    assert_eq!(new_mesh.vertex_count, orig_mesh.vertex_count);
    assert_eq!(new_mesh.faces.len(), orig_mesh.faces.len());
    assert_eq!(new_mesh.faces, orig_mesh.faces);

    // Verify controller roundtrip
    assert_eq!(new_body.controllers.len(), orig_body.controllers.len());
    assert_eq!(
        new_body.controllers[0].keys[0].values,
        orig_body.controllers[0].keys[0].values
    );
    assert_eq!(
        new_body.controllers[0].keys[1].values,
        orig_body.controllers[0].keys[1].values
    );

    // Verify skin node roundtrip
    let orig_skin = get_node(&original.root_node, "skin_node").unwrap();
    let new_skin = get_node(&re_read.root_node, "skin_node").unwrap();
    assert_eq!(
        new_skin.node_data.mesh().unwrap().vertex_count,
        orig_skin.node_data.mesh().unwrap().vertex_count
    );

    // Verify dummy node roundtrip
    let new_dummy = get_node(&re_read.root_node, "dummy").unwrap();
    assert_eq!(new_dummy.position[0], 10.0);
    assert!(!new_dummy.is_mesh());

    Ok(())
}

#[test]
fn test_double_roundtrip_stability() -> Result<(), Box<dyn std::error::Error>> {
    let original = create_test_model();

    // Write → Read → Write → Read
    let bytes1 = write_mdl_to_vec(&original)?;
    let read1 = read_mdl_from_bytes(&bytes1, None)?;
    let bytes2 = write_mdl_to_vec(&read1)?;
    let read2 = read_mdl_from_bytes(&bytes2, None)?;

    // Second-generation output should be identical
    assert_eq!(read2.node_count, read1.node_count);
    assert_eq!(read2.root_node.name, read1.root_node.name);
    assert_eq!(
        read2.root_node.children.len(),
        read1.root_node.children.len()
    );

    let body1 = get_node(&read1.root_node, "body_g").unwrap();
    let body2 = get_node(&read2.root_node, "body_g").unwrap();
    assert_eq!(
        body2.node_data.mesh().unwrap().faces,
        body1.node_data.mesh().unwrap().faces
    );
    assert_eq!(
        body2.controllers[0].keys[0].values,
        body1.controllers[0].keys[0].values
    );

    Ok(())
}

// ---------------------------------------------------------------------------
// MDX roundtrip tests
// ---------------------------------------------------------------------------

#[test]
fn test_mdx_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    // Build a model with actual vertex data (positions + normals + UV1).
    // This matches the most common vanilla pattern: flags 0x23, stride 32.
    let mesh_node = MdlNode {
        name: "mdx_mesh".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Mesh(MdlMesh {
            positions: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]],
            normals: vec![[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
            uv1: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            faces: vec![MdlFace {
                vertex_indices: [0, 1, 2],
                ..MdlFace::default()
            }],
            vertex_count: 3,
            render: true,
            ..MdlMesh::default()
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let mdl = Mdl {
        root_node: MdlNode {
            name: "mdx_test".to_string(),
            parent_index: None,
            children: vec![mesh_node],
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            node_data: MdlNodeData::Base,
            controllers: vec![],
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
        },
        supermodel_name: "NULL".to_string(),
        node_count: 2,
        classification: 0,
    };

    // Write MDL + MDX
    let result = write_mdl_with_mdx_to_vec(&mdl)?;
    assert!(
        !result.mdx_bytes.is_empty(),
        "MDX buffer should not be empty"
    );

    // Expected stride: positions(12) + normals(12) + UV1(8) = 32 bytes per vertex
    // Total MDX: 3 vertices × 32 = 96 bytes
    assert_eq!(result.mdx_bytes.len(), 96);

    // Read back with MDX data
    let re_read = read_mdl_from_bytes(&result.mdl_bytes, Some(&result.mdx_bytes))?;
    let mesh_back = get_node(&re_read.root_node, "mdx_mesh")
        .expect("Should find mdx_mesh node")
        .node_data
        .mesh()
        .expect("Should have mesh data");

    // Verify all attribute arrays survived roundtrip
    assert_eq!(mesh_back.positions.len(), 3);
    assert_eq!(mesh_back.positions[0], [1.0, 2.0, 3.0]);
    assert_eq!(mesh_back.positions[1], [4.0, 5.0, 6.0]);
    assert_eq!(mesh_back.positions[2], [7.0, 8.0, 9.0]);

    assert_eq!(mesh_back.normals.len(), 3);
    assert_eq!(mesh_back.normals[0], [0.0, 0.0, 1.0]);
    assert_eq!(mesh_back.normals[1], [0.0, 1.0, 0.0]);
    assert_eq!(mesh_back.normals[2], [1.0, 0.0, 0.0]);

    assert_eq!(mesh_back.uv1.len(), 3);
    assert_eq!(mesh_back.uv1[0], [0.0, 0.0]);
    assert_eq!(mesh_back.uv1[1], [1.0, 0.0]);
    assert_eq!(mesh_back.uv1[2], [0.5, 1.0]);

    // Absent attributes should be empty
    assert!(mesh_back.uv2.is_empty());
    assert!(mesh_back.uv3.is_empty());
    assert!(mesh_back.uv4.is_empty());
    assert!(mesh_back.vertex_colors.is_empty());
    assert!(mesh_back.tangent_space.is_empty());

    // Verify face data also survived
    assert_eq!(mesh_back.faces.len(), 1);
    assert_eq!(mesh_back.faces[0].vertex_indices, [0, 1, 2]);

    Ok(())
}

#[test]
fn test_mdx_all_attributes_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    // Test with all 8 vertex attributes populated.
    let mesh_node = MdlNode {
        name: "full_mesh".to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Mesh(MdlMesh {
            positions: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]],
            vertex_colors: vec![[255, 0, 0, 255], [0, 255, 0, 128]],
            uv1: vec![[0.0, 0.0], [1.0, 1.0]],
            uv2: vec![[0.5, 0.5], [0.25, 0.75]],
            uv3: vec![[0.1, 0.2], [0.3, 0.4]],
            uv4: vec![[0.9, 0.8], [0.7, 0.6]],
            tangent_space: vec![
                [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]],
            ],
            faces: vec![],
            vertex_count: 2,
            render: true,
            ..MdlMesh::default()
        }),
        controllers: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let mdl = Mdl {
        root_node: MdlNode {
            name: "full_test".to_string(),
            parent_index: None,
            children: vec![mesh_node],
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            node_data: MdlNodeData::Base,
            controllers: vec![],
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
        },
        supermodel_name: "NULL".to_string(),
        node_count: 2,
        classification: 0,
    };

    // Expected stride: 12+12+4+8+8+8+8+36 = 96 bytes per vertex
    let result = write_mdl_with_mdx_to_vec(&mdl)?;
    assert_eq!(result.mdx_bytes.len(), 2 * 96); // 2 vertices × 96 stride

    // Roundtrip read
    let re_read = read_mdl_from_bytes(&result.mdl_bytes, Some(&result.mdx_bytes))?;
    let mesh_back = get_node(&re_read.root_node, "full_mesh")
        .expect("Should find full_mesh node")
        .node_data
        .mesh()
        .expect("Should have mesh data");

    assert_eq!(mesh_back.positions, vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    assert_eq!(mesh_back.normals, vec![[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]]);
    assert_eq!(
        mesh_back.vertex_colors,
        vec![[255, 0, 0, 255], [0, 255, 0, 128]]
    );
    assert_eq!(mesh_back.uv1, vec![[0.0, 0.0], [1.0, 1.0]]);
    assert_eq!(mesh_back.uv2, vec![[0.5, 0.5], [0.25, 0.75]]);
    assert_eq!(mesh_back.uv3, vec![[0.1, 0.2], [0.3, 0.4]]);
    assert_eq!(mesh_back.uv4, vec![[0.9, 0.8], [0.7, 0.6]]);
    assert_eq!(mesh_back.tangent_space.len(), 2);
    assert_eq!(
        mesh_back.tangent_space[0],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    );

    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn get_node<'a>(node: &'a MdlNode, target: &str) -> Option<&'a MdlNode> {
    if node.name.eq_ignore_ascii_case(target) {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = get_node(child, target) {
            return Some(found);
        }
    }
    None
}
