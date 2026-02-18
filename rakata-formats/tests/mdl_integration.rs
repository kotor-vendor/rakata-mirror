use rakata_formats::{read_mdl, MdlNode};

#[test]
fn test_read_c_dewback_mdl() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Load the fixture
    let path = std::path::Path::new("../fixtures/c_dewback.mdl");
    let bytes = std::fs::read(path).map_err(|e| {
        eprintln!(
            "Failed to read fixture at {:?}. CWD: {:?}",
            path,
            std::env::current_dir()
        );
        e
    })?;

    // 2. Parse (without MDX for now, as we verify geometry headers first)
    // Note: read_mdl signature changed to accept Option<&[u8]>
    let mdl = read_mdl(&bytes, None).expect("Failed to parse c_dewback.mdl");

    // 3. Verify Header
    // Based on c_dewback knowledge (standard creature model):
    // Root name should be "c_dewback" or "c_dewback01" etc.
    // If our parser works, it should be the model name.
    assert!(
        mdl.root_node.name.to_lowercase().contains("dewback"),
        "Root node name '{}' does not contain 'dewback'",
        mdl.root_node.name
    );

    // 4. Verify Hierarchy
    // c_dewback has "Torso_g" under the hierarchy.

    let torso = get_node(&mdl.root_node, "Torso_g").expect("Could not find 'Torso_g' node");

    // Verify it is a mesh
    assert!(torso.is_mesh(), "Torso_g should be a mesh node");

    // Verify mesh header was parsed (even if empty vertices due to missing MDX)
    assert!(
        torso.mesh.is_some(),
        "Torso_g should have a parsed mesh struct"
    );
    let mesh = torso.mesh.as_ref().unwrap();

    // In c_dewback, Torso_g definitely has vertices (stored in MDX usually).
    // We expect vertex_count > 0 even if we didn't provide MDX (we read the count from header).
    println!("Torso Vertex Count: {}", mesh.vertex_count);
    assert!(
        mesh.vertex_count > 0,
        "Torso should have vertices declared in header"
    );

    // Verify Controllers
    // Torso_g likely has some animation controllers (e.g. Position/Rotation).
    println!("Torso Controllers: {}", torso.controllers.len());
    // Most nodes have at least one controller (e.g. static position key)
    if !torso.controllers.is_empty() {
        let c = &torso.controllers[0];
        println!("Controller 0 Type: {:?}", c.controller_type);
        println!("Controller 0 Keys: {}", c.keys.len());
        // assert!(c.keys.len() > 0, "Should have parsed keys for controller");
    }

    Ok(())
}

#[test]
fn test_read_mdl_with_synthetic_mdx() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::path::Path::new("../fixtures/c_dewback.mdl");
    let bytes = std::fs::read(path)?;

    // Create a large dummy MDX buffer.
    // We don't know the exact offsets c_dewback expects without parsing,
    // but usually they are within the first few hundred KB for a model like this.
    // Providing a 1MB buffer of zeros should allow the parser to "read" vertices
    // (resulting in (0.0, 0.0, 0.0)) without panicking or erroring.
    let mdx_data = vec![0u8; 1024 * 1024];

    let mdl = read_mdl(&bytes, Some(&mdx_data)).expect("Should parse with MDX provided");

    let torso = get_node(&mdl.root_node, "Torso_g").unwrap();
    let mesh = torso.mesh.as_ref().unwrap();

    // Verify that vertices were actually read into the vector
    assert_eq!(
        mesh.vertices.len(),
        mesh.vertex_count as usize,
        "Should have read vertices from synthetic MDX"
    );

    // Verify they are zeroed (since our buffer was zeroed)
    assert_eq!(mesh.vertices[0], [0.0, 0.0, 0.0]);

    Ok(())
}

#[test]
fn test_read_mdl_rejects_truncated_file() {
    let bytes = vec![0u8; 10]; // Less than wrapper size
    let result = read_mdl(&bytes, None);
    assert!(
        result.is_err(),
        "Should reject truncated file (wrapper check)"
    );
}

#[test]
fn test_read_mdl_rejects_invalid_header_bounds() {
    // 12 byte wrapper + 1 byte header (truncated header)
    let bytes = vec![0u8; 13];
    let result = read_mdl(&bytes, None);
    assert!(result.is_err(), "Should reject truncated header");
}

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
