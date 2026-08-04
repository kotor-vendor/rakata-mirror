use rakata_formats::{
    assign_inverted_counters, read_mdl_from_bytes, write_mdl_to_vec, write_mdl_with_mdx_to_vec,
    AabbNode, Mdl, MdlAabb, MdlAnimMesh, MdlCamera, MdlController, MdlControllerType, MdlDangly,
    MdlEmitter, MdlFace, MdlKey, MdlLight, MdlMesh, MdlNode, MdlNodeData, MdlReference, MdlSaber,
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
        name: "body_g".into(),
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
                raw_column_count: 3,
                key_unknown_04: [0; 2],
                key_unknown_0d: [0; 3],
            },
            MdlController {
                controller_type: MdlControllerType::ORIENTATION,
                keys: vec![MdlKey {
                    time: 0.0,
                    values: vec![0.0, 0.0, 0.0, 1.0],
                }],
                raw_column_count: 4,
                key_unknown_04: [0; 2],
                key_unknown_0d: [0; 3],
            },
        ],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let skin_node = MdlNode {
        name: "skin_node".into(),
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
            mdx_bone_weights_offset: -1,
            mdx_bone_indices_offset: -1,
            bone_weights: vec![],
            bone_indices: vec![],
            bonemap: vec![],
            // 2 bones: inverse bind rotations (identity quaternions)
            qbone_ref_inv: vec![
                [1.0, 0.0, 0.0, 0.0],     // bone 0: identity
                [0.707, 0.0, 0.707, 0.0], // bone 1: 90deg around Y
            ],
            // 2 bones: inverse bind translations
            tbone_ref_inv: vec![
                [0.0, 0.0, 0.0], // bone 0: origin
                [1.0, 2.0, 0.0], // bone 1: offset
            ],
            // 2 bones: map local index -> global skeleton node index
            bone_constant_indices: vec![5, 12],
            bone_node_numbers: [0u16; 16],
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let dummy = MdlNode {
        name: "dummy".into(),
        parent_index: None,
        children: vec![],
        position: [10.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Base,
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let camera = MdlNode {
        name: "camera_1".into(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 10.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Camera(MdlCamera::new()),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let reference = MdlNode {
        name: "ref_1".into(),
        parent_index: None,
        children: vec![],
        position: [5.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Reference(MdlReference {
            ref_model: "fx_spark".into(),
            reattachable: 0,
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let light = MdlNode {
        name: "light_1".into(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 5.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Light(MdlLight {
            flare_radius: 1.5,
            priority: 3,
            shadow: 0,
            generateflare: 1,
            flare_sizes: vec![0.5, 1.0, 0.25],
            flare_positions: vec![0.0, 0.3, 0.7],
            flare_color_shifts: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            flare_texture_names: vec![
                "fxpa_flare1".into(),
                "fxpa_flare2".into(),
                "fxpa_flare3".into(),
            ],
            ..MdlLight::default()
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let emitter = MdlNode {
        name: "emit_1".into(),
        parent_index: None,
        children: vec![],
        position: [2.0, 3.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Emitter(MdlEmitter {
            update: "Fountain".into(),
            render: "Normal".into(),
            blend: "Normal".into(),
            texture: "fxpa_smoke".into(),
            chunk_name: "".into(),
            blast_radius: 1.5,
            x_grid: 5,
            y_grid: 5,
            render_order: 1,
            ..MdlEmitter::default()
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let dangly = MdlNode {
        name: "hair_g".into(),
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
            dangly_vertices: vec![],
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let anim_mesh = MdlNode {
        name: "anim_mesh_1".into(),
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
            data_ptr_1: 0,
            data_count_1: 0,
            padding_24: 0,
            anim_vertices_ptr: 0,
            anim_tex_vertices_ptr: 0,
            anim_vertices_count: 0,
            anim_tex_vertices_count: 0,
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let aabb_node = MdlNode {
        name: "aabb_walk".into(),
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
            aabb_tree: None,
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let saber_node = MdlNode {
        name: "saber_blade".into(),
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
            saber_verts: vec![],
            saber_uvs: vec![],
            saber_normals: vec![],
            gl_pool_vert: 0,
            gl_pool_index: 0,
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let root = MdlNode {
        name: "test_model".into(),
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
            raw_column_count: 3,
            key_unknown_04: [0; 2],
            key_unknown_0d: [0; 3],
        }],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    Mdl {
        root_node: root,
        supermodel_name: "NULL".into(),
        node_count: 12,
        classification: 0,
        subclassification: 0,
        affected_by_fog: 0,
        geometry_fn_ptr1: 0,
        geometry_fn_ptr2: 0,
        model_type: 2,
        bounding_box: [0.0; 6],
        radius: 0.0,
        animation_scale: 1.0,
        animations: vec![],
        anim_root_node: None,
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
    // With no MDX data, the model should still parse correctly.
    // New header fields are populated from the binary header.

    // All direct children should have root (node_id 0) as parent
    for child in &mdl.root_node.children {
        assert_eq!(
            child.parent_index,
            Some(0),
            "child '{}' should have parent_index Some(0)",
            child.name
        );
    }

    // Hierarchy traversal - find body_g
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
        assert_eq!(light_data.flare_radius, 1.5);
        assert_eq!(light_data.priority, 3);
        assert_eq!(light_data.num_dynamic_types, 1);
        assert_eq!(light_data.affectdynamic, 1);
        assert_eq!(light_data.shadow, 0);
        assert_eq!(light_data.ambientonly, 0);
        assert_eq!(light_data.generateflare, 1);
        assert_eq!(light_data.fading_light, 1);
        // Flare arrays roundtrip
        assert_eq!(light_data.flare_sizes, vec![0.5, 1.0, 0.25]);
        assert_eq!(light_data.flare_positions, vec![0.0, 0.3, 0.7]);
        assert_eq!(
            light_data.flare_color_shifts,
            vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        );
        assert_eq!(
            light_data.flare_texture_names,
            vec!["fxpa_flare1", "fxpa_flare2", "fxpa_flare3"]
        );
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
        assert!(aabb_data.aabb_tree.is_none(), "synthetic AABB with no tree");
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
        assert_eq!(saber_data.gl_pool_vert, 0);
        assert_eq!(saber_data.gl_pool_index, 0);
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

    // Write -> Read -> Write -> Read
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
        name: "mdx_mesh".into(),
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
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let mdl = Mdl {
        root_node: MdlNode {
            name: "mdx_test".into(),
            parent_index: None,
            children: vec![mesh_node],
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            node_data: MdlNodeData::Base,
            controllers: vec![],
            orphan_controller_data: vec![],
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
        },
        supermodel_name: "NULL".into(),
        node_count: 2,
        classification: 0,
        subclassification: 0,
        affected_by_fog: 0,
        geometry_fn_ptr1: 0,
        geometry_fn_ptr2: 0,
        model_type: 2,
        bounding_box: [0.0; 6],
        radius: 0.0,
        animation_scale: 1.0,
        animations: vec![],
        anim_root_node: None,
    };

    // Write MDL + MDX
    let result = write_mdl_with_mdx_to_vec(&mdl)?;
    assert!(
        !result.mdx_bytes.is_empty(),
        "MDX buffer should not be empty"
    );

    // Expected stride: positions(12) + normals(12) + UV1(8) = 32 bytes per vertex
    // Total MDX: 3 vertices × 32 = 96 data + 32 terminator row = 128 bytes
    // (Single mesh = last mesh, so no inter-mesh alignment padding.)
    assert_eq!(result.mdx_bytes.len(), 128);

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
        name: "full_mesh".into(),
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
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let mdl = Mdl {
        root_node: MdlNode {
            name: "full_test".into(),
            parent_index: None,
            children: vec![mesh_node],
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            node_data: MdlNodeData::Base,
            controllers: vec![],
            orphan_controller_data: vec![],
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
        },
        supermodel_name: "NULL".into(),
        node_count: 2,
        classification: 0,
        subclassification: 0,
        affected_by_fog: 0,
        geometry_fn_ptr1: 0,
        geometry_fn_ptr2: 0,
        model_type: 2,
        bounding_box: [0.0; 6],
        radius: 0.0,
        animation_scale: 1.0,
        animations: vec![],
        anim_root_node: None,
    };

    // Expected stride: 12+12+4+8+8+8+8+36 = 96 bytes per vertex
    // Total MDX: 2 vertices × 96 = 192 data + 96 terminator row = 288 bytes
    let result = write_mdl_with_mdx_to_vec(&mdl)?;
    assert_eq!(result.mdx_bytes.len(), 288);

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

#[test]
fn test_mdx_double_roundtrip_byte_exact() -> Result<(), Box<dyn std::error::Error>> {
    // Write a model with MDX, read it back, write again - MDX bytes must be identical.
    // This proves our terminator formula produces stable, byte-exact self-roundtrip.
    let mdl = create_test_model();
    let result1 = write_mdl_with_mdx_to_vec(&mdl)?;

    let re_read = read_mdl_from_bytes(&result1.mdl_bytes, Some(&result1.mdx_bytes))?;
    let result2 = write_mdl_with_mdx_to_vec(&re_read)?;

    assert_eq!(
        result1.mdx_bytes.len(),
        result2.mdx_bytes.len(),
        "MDX size should be identical after double roundtrip"
    );
    assert_eq!(
        result1.mdx_bytes, result2.mdx_bytes,
        "MDX bytes should be byte-exact after double roundtrip"
    );
    assert_eq!(
        result1.mdl_bytes, result2.mdl_bytes,
        "MDL bytes should be byte-exact after double roundtrip"
    );

    Ok(())
}

#[test]
fn test_mdx_source_payload_is_ignored_for_write() -> Result<(), Box<dyn std::error::Error>> {
    let mesh_node = MdlNode {
        name: "preserve_mesh".into(),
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
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let mdl = Mdl {
        root_node: MdlNode {
            name: "preserve_test".into(),
            parent_index: None,
            children: vec![mesh_node],
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            node_data: MdlNodeData::Base,
            controllers: vec![],
            orphan_controller_data: vec![],
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
        },
        supermodel_name: "NULL".into(),
        node_count: 2,
        classification: 0,
        subclassification: 0,
        affected_by_fog: 0,
        geometry_fn_ptr1: 0,
        geometry_fn_ptr2: 0,
        model_type: 2,
        bounding_box: [0.0; 6],
        radius: 0.0,
        animation_scale: 1.0,
        animations: vec![],
        anim_root_node: None,
    };

    let canonical = write_mdl_with_mdx_to_vec(&mdl)?;
    assert!(!canonical.mdx_bytes.is_empty());

    let parsed = read_mdl_from_bytes(&canonical.mdl_bytes, Some(&canonical.mdx_bytes))?;

    // Re-write from parsed data - writer derives everything from struct fields.
    let rewritten = write_mdl_with_mdx_to_vec(&parsed)?;
    assert_eq!(
        rewritten.mdl_bytes, canonical.mdl_bytes,
        "writer output must be deterministic from parsed structure"
    );
    assert_eq!(
        rewritten.mdx_bytes, canonical.mdx_bytes,
        "writer output must be deterministic from parsed structure"
    );

    Ok(())
}

/// Verifies that MDX vertex data is assigned to the correct mesh when skin
/// and non-skin nodes are interleaved in the tree.
///
/// This test places a Skin node BEFORE a plain Mesh node in DFS order, with
/// distinct vertex data for each. The writer emits MDX in non-skin-first
/// order (Mesh data first, then Skin data). The reader must use the same
/// ordering to assign vertex data to the correct mesh node.
///
/// If the reader used DFS ordering instead, the Skin node would get the Mesh
/// node's vertex data and vice versa - this test catches that bug.
#[test]
fn test_mdx_skin_ordering() -> Result<(), Box<dyn std::error::Error>> {
    // Skin node appears first in DFS (child index 0).
    // Distinct vertex data: positions at [1,1,1] and [2,2,2].
    let skin_child = MdlNode {
        name: "skin_first".into(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Skin(rakata_formats::MdlSkin {
            mesh: MdlMesh {
                positions: vec![[1.0, 1.0, 1.0], [2.0, 2.0, 2.0]],
                normals: vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
                uv1: vec![[0.0, 0.0], [1.0, 1.0]],
                faces: vec![],
                vertex_count: 2,
                render: true,
                ..MdlMesh::default()
            },
            mdx_bone_weights_offset: -1,
            mdx_bone_indices_offset: -1,
            bone_weights: vec![],
            bone_indices: vec![],
            bonemap: vec![],
            qbone_ref_inv: vec![],
            tbone_ref_inv: vec![],
            bone_constant_indices: vec![],
            bone_node_numbers: [0u16; 16],
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    // Plain Mesh node appears second in DFS (child index 1).
    // Distinct vertex data: positions at [10,10,10] and [20,20,20].
    let mesh_child = MdlNode {
        name: "mesh_second".into(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Mesh(MdlMesh {
            positions: vec![[10.0, 10.0, 10.0], [20.0, 20.0, 20.0]],
            normals: vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            uv1: vec![[0.5, 0.5], [0.25, 0.75]],
            faces: vec![],
            vertex_count: 2,
            render: true,
            ..MdlMesh::default()
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let mdl = Mdl {
        root_node: MdlNode {
            name: "ordering_test".into(),
            parent_index: None,
            // skin_first BEFORE mesh_second in DFS order
            children: vec![skin_child, mesh_child],
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            node_data: MdlNodeData::Base,
            controllers: vec![],
            orphan_controller_data: vec![],
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
        },
        supermodel_name: "NULL".into(),
        node_count: 3,
        classification: 0,
        subclassification: 0,
        affected_by_fog: 0,
        geometry_fn_ptr1: 0,
        geometry_fn_ptr2: 0,
        model_type: 2,
        bounding_box: [0.0; 6],
        radius: 0.0,
        animation_scale: 1.0,
        animations: vec![],
        anim_root_node: None,
    };

    // Write MDL + MDX (writer uses non-skin-first: mesh_second data first,
    // then skin_first data).
    let result = write_mdl_with_mdx_to_vec(&mdl)?;
    assert!(
        !result.mdx_bytes.is_empty(),
        "MDX buffer should not be empty"
    );

    // Read back - reader must use non-skin-first ordering to match.
    let re_read = read_mdl_from_bytes(&result.mdl_bytes, Some(&result.mdx_bytes))?;

    // Verify the skin node got its OWN vertex data (not the mesh's).
    let skin_back = get_node(&re_read.root_node, "skin_first")
        .expect("Should find skin_first")
        .node_data
        .mesh()
        .expect("Should have mesh data");
    assert_eq!(
        skin_back.positions,
        vec![[1.0, 1.0, 1.0], [2.0, 2.0, 2.0]],
        "skin node should have its own positions, not the mesh node's"
    );
    assert_eq!(
        skin_back.normals,
        vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
        "skin node should have its own normals"
    );
    assert_eq!(
        skin_back.uv1,
        vec![[0.0, 0.0], [1.0, 1.0]],
        "skin node should have its own UVs"
    );

    // Verify the mesh node got its OWN vertex data (not the skin's).
    let mesh_back = get_node(&re_read.root_node, "mesh_second")
        .expect("Should find mesh_second")
        .node_data
        .mesh()
        .expect("Should have mesh data");
    assert_eq!(
        mesh_back.positions,
        vec![[10.0, 10.0, 10.0], [20.0, 20.0, 20.0]],
        "mesh node should have its own positions, not the skin node's"
    );
    assert_eq!(
        mesh_back.normals,
        vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
        "mesh node should have its own normals"
    );
    assert_eq!(
        mesh_back.uv1,
        vec![[0.5, 0.5], [0.25, 0.75]],
        "mesh node should have its own UVs"
    );

    Ok(())
}

// ---------------------------------------------------------------------------
// AABB tree tests
// ---------------------------------------------------------------------------

/// Verifies that an AABB tree survives a write -> read roundtrip with all
/// fields intact: bounding boxes, face indices, split flags, and tree topology.
#[test]
fn test_aabb_tree_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    // Build a small AABB tree: root (internal) with 2 leaf children.
    //
    //        root (internal, face=-1, split=1 (+X))
    //       /    \
    //    left     right
    //  (face=0)  (face=1)
    let tree = AabbNode {
        box_min: [-1.0, -1.0, -1.0],
        box_max: [1.0, 1.0, 1.0],
        face_index: -1,
        split_direction_flags: 1, // +X
        left: Some(Box::new(AabbNode {
            box_min: [-1.0, -1.0, -1.0],
            box_max: [0.0, 1.0, 1.0],
            face_index: 0,
            split_direction_flags: 0,
            left: None,
            right: None,
        })),
        right: Some(Box::new(AabbNode {
            box_min: [0.0, -1.0, -1.0],
            box_max: [1.0, 1.0, 1.0],
            face_index: 1,
            split_direction_flags: 0,
            left: None,
            right: None,
        })),
    };

    let aabb_node = MdlNode {
        name: "walk_mesh".into(),
        parent_index: None,
        children: vec![],
        position: [0.0, 0.0, 0.0],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Aabb(MdlAabb {
            mesh: MdlMesh {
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
                ..MdlMesh::default()
            },
            aabb_tree: Some(Box::new(tree.clone())),
        }),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };

    let mdl = Mdl {
        root_node: MdlNode {
            name: "aabb_test".into(),
            parent_index: None,
            children: vec![aabb_node],
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            node_data: MdlNodeData::Base,
            controllers: vec![],
            orphan_controller_data: vec![],
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
        },
        supermodel_name: "NULL".into(),
        node_count: 2,
        classification: 0,
        subclassification: 0,
        affected_by_fog: 0,
        geometry_fn_ptr1: 0,
        geometry_fn_ptr2: 0,
        model_type: 2,
        bounding_box: [0.0; 6],
        radius: 0.0,
        animation_scale: 1.0,
        animations: vec![],
        anim_root_node: None,
    };

    // Write -> read
    let bytes = write_mdl_to_vec(&mdl)?;
    let re_read = read_mdl_from_bytes(&bytes, None)?;

    let walk = get_node(&re_read.root_node, "walk_mesh").expect("Should find walk_mesh");
    assert!(walk.is_aabb(), "walk_mesh should be AABB node");

    if let MdlNodeData::Aabb(aabb_data) = &walk.node_data {
        assert_eq!(aabb_data.mesh.faces.len(), 2);
        assert_eq!(aabb_data.mesh.vertex_count, 4);

        let read_tree = aabb_data
            .aabb_tree
            .as_ref()
            .expect("AABB tree should be present after roundtrip");

        // Root node
        assert_eq!(read_tree.box_min, [-1.0, -1.0, -1.0]);
        assert_eq!(read_tree.box_max, [1.0, 1.0, 1.0]);
        assert_eq!(read_tree.face_index, -1);
        assert_eq!(read_tree.split_direction_flags, 1);

        // Left child (leaf, face 0)
        let left = read_tree
            .left
            .as_ref()
            .expect("Root should have left child");
        assert_eq!(left.box_min, [-1.0, -1.0, -1.0]);
        assert_eq!(left.box_max, [0.0, 1.0, 1.0]);
        assert_eq!(left.face_index, 0);
        assert_eq!(left.split_direction_flags, 0);
        assert!(left.left.is_none(), "Leaf should have no left child");
        assert!(left.right.is_none(), "Leaf should have no right child");

        // Right child (leaf, face 1)
        let right = read_tree
            .right
            .as_ref()
            .expect("Root should have right child");
        assert_eq!(right.box_min, [0.0, -1.0, -1.0]);
        assert_eq!(right.box_max, [1.0, 1.0, 1.0]);
        assert_eq!(right.face_index, 1);
        assert_eq!(right.split_direction_flags, 0);
        assert!(right.left.is_none(), "Leaf should have no left child");
        assert!(right.right.is_none(), "Leaf should have no right child");

        // Full tree equality via PartialEq
        assert_eq!(**read_tree, tree, "Full tree should match via PartialEq");
    } else {
        panic!("walk_mesh should have Aabb node data");
    }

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

// ---------------------------------------------------------------------------
// Geometry computation helper tests
// ---------------------------------------------------------------------------

/// Unit square mesh: 4 vertices forming a 1×1 square in the XY plane, 2 faces.
fn make_unit_square() -> MdlMesh {
    MdlMesh {
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        faces: vec![
            MdlFace {
                vertex_indices: [0, 1, 2],
                ..MdlFace::default()
            },
            MdlFace {
                vertex_indices: [0, 2, 3],
                ..MdlFace::default()
            },
        ],
        vertex_count: 4,
        ..MdlMesh::default()
    }
}

#[test]
fn test_compute_bounding_box() {
    let mesh = make_unit_square();
    let (bmin, bmax) = mesh.compute_bounding_box().unwrap();
    assert_eq!(bmin, [0.0, 0.0, 0.0]);
    assert_eq!(bmax, [1.0, 1.0, 0.0]);
}

#[test]
fn test_compute_bounding_box_empty() {
    let mesh = MdlMesh::default();
    assert!(mesh.compute_bounding_box().is_none());
}

#[test]
fn test_compute_bounding_sphere() {
    let mesh = make_unit_square();
    let (center, radius) = mesh.compute_bounding_sphere().unwrap();
    // Centroid of (0,0,0), (1,0,0), (1,1,0), (0,1,0) = (0.5, 0.5, 0)
    assert!((center[0] - 0.5).abs() < 1e-6);
    assert!((center[1] - 0.5).abs() < 1e-6);
    assert!((center[2] - 0.0).abs() < 1e-6);
    // Max distance from center to any corner: sqrt(0.5^2 + 0.5^2) = sqrt(0.5) ≈ 0.7071
    let expected_radius = (0.5f32).sqrt();
    assert!(
        (radius - expected_radius).abs() < 1e-5,
        "radius={} expected={}",
        radius,
        expected_radius
    );
}

#[test]
fn test_compute_total_surface_area() {
    let mesh = make_unit_square();
    let area = mesh.compute_total_surface_area();
    // Two right triangles each with area 0.5 => total 1.0
    assert!((area - 1.0).abs() < 1e-5, "area={} expected=1.0", area);
}

#[test]
fn test_recompute_face_planes() {
    let mut mesh = make_unit_square();
    mesh.recompute_face_planes();
    // Both faces lie in the XY plane, so normal should be [0, 0, 1] or [0, 0, -1]
    // depending on winding. With CCW winding (0->1->2): cross((1,0,0), (1,1,0)) = (0,0,1)
    for face in &mesh.faces {
        assert!(
            (face.plane_normal[2].abs() - 1.0).abs() < 1e-5,
            "normal z should be ±1, got {:?}",
            face.plane_normal
        );
        assert!((face.plane_normal[0]).abs() < 1e-5);
        assert!((face.plane_normal[1]).abs() < 1e-5);
    }
    // For the first face with v0=(0,0,0), distance = -dot((0,0,1), (0,0,0)) = 0
    assert!(
        mesh.faces[0].plane_distance.abs() < 1e-5,
        "distance={} expected ~0",
        mesh.faces[0].plane_distance
    );
}

#[test]
fn test_compute_face_adjacency() {
    let mut mesh = make_unit_square();
    mesh.compute_face_adjacency();
    // Faces 0 (0,1,2) and 1 (0,2,3) share edge (0,2).
    // Face 0 edge (v2,v0) = (2,0) => adjacent[2] = face 1
    // Face 1 edge (v0,v2) = (0,2) => adjacent[0] = face 0
    assert_eq!(
        mesh.faces[0].adjacent[2], 1,
        "face 0 edge 2 should be adjacent to face 1"
    );
    assert_eq!(
        mesh.faces[1].adjacent[0], 0,
        "face 1 edge 0 should be adjacent to face 0"
    );
    // Other edges are boundary (no neighbor)
    assert_eq!(mesh.faces[0].adjacent[0], 0xFFFF, "face 0 edge 0 boundary");
    assert_eq!(mesh.faces[0].adjacent[1], 0xFFFF, "face 0 edge 1 boundary");
    assert_eq!(mesh.faces[1].adjacent[1], 0xFFFF, "face 1 edge 1 boundary");
    assert_eq!(mesh.faces[1].adjacent[2], 0xFFFF, "face 1 edge 2 boundary");
}

#[test]
fn test_compute_face_adjacency_with_duplicate_vertices() {
    // Test position-based matching: two triangles share an edge at the same
    // position but via different vertex indices (simulating UV seam).
    let mut mesh = MdlMesh {
        positions: vec![
            [0.0, 0.0, 0.0],  // 0 - shared position with 3
            [1.0, 0.0, 0.0],  // 1 - shared position with 4
            [0.5, 1.0, 0.0],  // 2
            [0.0, 0.0, 0.0],  // 3 - duplicate of 0
            [1.0, 0.0, 0.0],  // 4 - duplicate of 1
            [0.5, -1.0, 0.0], // 5
        ],
        faces: vec![
            MdlFace {
                vertex_indices: [0, 1, 2],
                ..MdlFace::default()
            },
            MdlFace {
                vertex_indices: [4, 3, 5], // reversed winding, different indices
                ..MdlFace::default()
            },
        ],
        vertex_count: 6,
        ..MdlMesh::default()
    };
    mesh.compute_face_adjacency();
    // Edge (0,1) of face 0 should match edge (4,3) of face 1 via position matching.
    assert_eq!(
        mesh.faces[0].adjacent[0], 1,
        "face 0 edge (0,1) should find face 1 via position match"
    );
    assert_eq!(
        mesh.faces[1].adjacent[0], 0,
        "face 1 edge (4,3) should find face 0 via position match"
    );
}

#[test]
fn test_recompute_derived_fields() {
    let mut mesh = make_unit_square();
    mesh.recompute_derived_fields();
    // Check that all fields were updated
    assert_eq!(mesh.bounding_min, [0.0, 0.0, 0.0]);
    assert_eq!(mesh.bounding_max, [1.0, 1.0, 0.0]);
    assert!((mesh.total_surface_area - 1.0).abs() < 1e-5);
    assert!(mesh.bsphere_radius > 0.0);
    // Adjacency should be computed
    assert_eq!(mesh.faces[0].adjacent[2], 1);
}

// ---------------------------------------------------------------------------
// Inverted counter tests
// ---------------------------------------------------------------------------

/// Helper: creates a mesh node with no geometry (just for counter testing).
fn make_mesh_node(name: &str) -> MdlNode {
    MdlNode {
        name: name.to_string(),
        parent_index: None,
        children: vec![],
        position: [0.0; 3],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Mesh(MdlMesh::default()),
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    }
}

fn flat_mesh_tree(n: usize) -> MdlNode {
    MdlNode {
        name: "root".into(),
        parent_index: None,
        children: (0..n).map(|i| make_mesh_node(&format!("m{i}"))).collect(),
        position: [0.0; 3],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Base,
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    }
}

/// The region where the derived function and the formula it replaced disagree.
///
/// They agree for every counter below 300, which is why the earlier tests
/// passed against the wrong function: their deepest case was the wrap at 100.
/// Only a model with at least 300 meshes discriminates.
#[test]
fn test_assign_inverted_counters_past_the_divergence() {
    let mut root = flat_mesh_tree(401);
    assign_inverted_counters(&mut root);
    let got: Vec<u32> = root
        .children
        .iter()
        .map(|c| c.node_data.mesh().unwrap().inverted_counter)
        .collect();

    // Counter 300 and 301 sit inside the run below the 400 checkpoint.
    assert_eq!(got[299], 300, "counter 300");
    assert_eq!(got[300], 299, "counter 301");
    // 400 is a checkpoint, where the value equals the counter.
    assert_eq!(got[399], 400, "counter 400 is a checkpoint");
    // 401 opens the next run, below the 800 checkpoint.
    assert_eq!(got[400], 799, "counter 401");

    // The replaced formula gave 500, 799, 1200 and 1599 at these four.
    assert_ne!(got[299], 500);
    assert_ne!(got[399], 1200);
}

/// `99` is a real gap in the sequence, not an off-by-one.
#[test]
fn test_inverted_counter_never_emits_99() {
    let mut root = flat_mesh_tree(2000);
    assign_inverted_counters(&mut root);
    let values: Vec<u32> = root
        .children
        .iter()
        .map(|c| c.node_data.mesh().unwrap().inverted_counter)
        .collect();
    assert!(!values.contains(&99), "99 is never produced");

    let mut sorted = values.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), values.len(), "values must be distinct");
}

#[test]
fn test_assign_inverted_counters_single() {
    let mut root = make_mesh_node("root");
    assign_inverted_counters(&mut root);
    // The first run descends from 98, so counter 1 yields 98.
    assert_eq!(
        root.node_data.mesh().unwrap().inverted_counter,
        98,
        "first mesh should get counter 98"
    );
}

#[test]
fn test_assign_inverted_counters_sequence() {
    // Build a tree with 5 mesh children under a non-mesh root.
    let mut root = MdlNode {
        name: "root".into(),
        parent_index: None,
        children: (0..5).map(|i| make_mesh_node(&format!("m{}", i))).collect(),
        position: [0.0; 3],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Base,
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };
    assign_inverted_counters(&mut root);
    // counter 1..5, expected: 98, 97, 96, 95, 94
    let counters: Vec<u32> = root
        .children
        .iter()
        .map(|c| c.node_data.mesh().unwrap().inverted_counter)
        .collect();
    assert_eq!(counters, vec![98, 97, 96, 95, 94]);
}

#[test]
fn test_assign_inverted_counters_wraps_at_100() {
    // Build a flat tree with 100 mesh children to test the boundary.
    let mut root = MdlNode {
        name: "root".into(),
        parent_index: None,
        children: (0..100)
            .map(|i| make_mesh_node(&format!("m{}", i)))
            .collect(),
        position: [0.0; 3],
        rotation: [1.0, 0.0, 0.0, 0.0],
        node_data: MdlNodeData::Base,
        controllers: vec![],
        orphan_controller_data: vec![],
        header_padding_02: [0; 2],
        header_padding_06: [0; 2],
    };
    assign_inverted_counters(&mut root);
    let counters: Vec<u32> = root
        .children
        .iter()
        .map(|c| c.node_data.mesh().unwrap().inverted_counter)
        .collect();
    // Sequence: counter 1->98, 2->97, ..., 99->0, 100->100
    assert_eq!(counters[0], 98, "first");
    assert_eq!(counters[98], 0, "counter 99 => 0");
    assert_eq!(counters[99], 100, "counter 100 => 100");
}
