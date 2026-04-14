use std::panic::{catch_unwind, RefUnwindSafe};

use rakata_core::{ResRef, ResourceId, ResourceTypeCode};
use rakata_formats::{
    pack_resource_id, read_bif_from_bytes, read_dds_from_bytes, read_erf_from_bytes,
    read_gff_from_bytes, read_key_from_bytes, read_rim_from_bytes, read_tga_from_bytes,
    read_tlk_from_bytes, read_tpc_from_bytes, read_twoda_from_bytes, write_bif_to_vec,
    write_dds_to_vec, write_key_to_vec, write_tpc_to_vec, Bif, Dds, DdsD3dFormat, DdsNewD3dParams,
    Key, Tpc, TpcHeader,
};

const TEST_2DA: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.2da"
));
const TEST_TLK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.tlk"
));
const TEST_GFF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.gff"
));
const TEST_ERF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.erf"
));
const TEST_RIM: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.rim"
));
const TEST_TGA: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/textures/cube/cm_506ond.tga"
));

fn mutation_cases(seed: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();

    for &len in &[0_usize, 1, 2, 4, 8, 16] {
        out.push(seed[..seed.len().min(len)].to_vec());
    }
    if !seed.is_empty() {
        out.push(seed[..seed.len() / 2].to_vec());
    }
    if seed.len() > 1 {
        out.push(seed[..seed.len() - 1].to_vec());
    }

    if !seed.is_empty() {
        let mut mutated = seed.to_vec();
        mutated[0] ^= 0xFF;
        out.push(mutated);
    }

    let len = seed.len();
    let positions = [
        0,
        1,
        2,
        3,
        4,
        7,
        8,
        15,
        16,
        31,
        len / 4,
        len / 2,
        len.saturating_sub(1),
    ];

    for &pos in &positions {
        if pos < len {
            let mut mutated = seed.to_vec();
            mutated[pos] = mutated[pos].wrapping_add(0x5A);
            out.push(mutated);
        }
    }

    if !seed.is_empty() {
        let mut appended = seed.to_vec();
        appended.extend_from_slice(&[0x13, 0x37, 0xC0, 0xDE]);
        out.push(appended);
    }

    out
}

fn assert_parser_no_panics_on_mutations<T, E, F>(name: &str, seed: &[u8], parse: F)
where
    F: Fn(&[u8]) -> Result<T, E> + RefUnwindSafe,
{
    for (index, candidate) in mutation_cases(seed).iter().enumerate() {
        let outcome = catch_unwind(|| {
            let _ = parse(candidate);
        });
        assert!(
            outcome.is_ok(),
            "{name} parser panicked on mutation index {index} (len={})",
            candidate.len()
        );
    }
}

fn synthetic_key_seed() -> Vec<u8> {
    let mut key = Key::new();
    key.push_bif_entry("data/sample.bif", 128, 0);
    let resource_id = pack_resource_id(0, 0).expect("resource id should pack");
    key.push_resource(
        ResRef::new("test_res").expect("valid resref"),
        ResourceTypeCode::from_raw_id(2010),
        resource_id.into(),
    );
    write_key_to_vec(&key).expect("key write should succeed")
}

fn synthetic_bif_seed() -> Vec<u8> {
    let mut bif = Bif::new();
    bif.push_resource(
        ResourceId::from_raw(0_u32),
        ResourceTypeCode::from_raw_id(2010),
        vec![0xDE, 0xAD, 0xBE, 0xEF],
    );
    write_bif_to_vec(&bif).expect("bif write should succeed")
}

fn synthetic_tpc_seed() -> Vec<u8> {
    let header = TpcHeader {
        data_size: 0,
        alpha_test: 1.0,
        width: 2,
        height: 2,
        pixel_type: 4,
        mipmap_count: 1,
        reserved: [0_u8; 114],
    };
    let tpc = Tpc::new(header, vec![0x11; 16], b"mipmap 0\n".to_vec());
    write_tpc_to_vec(&tpc).expect("tpc write should succeed")
}

fn synthetic_dds_seed() -> Vec<u8> {
    let dds = Dds::new_d3d(DdsNewD3dParams {
        height: 4,
        width: 4,
        depth: None,
        format: DdsD3dFormat::DXT1,
        mipmap_levels: Some(1),
        caps2: None,
    })
    .expect("create should succeed");
    write_dds_to_vec(&dds).expect("dds write should succeed")
}

#[test]
fn gff_parser_handles_mutation_campaign_without_panics() {
    assert_parser_no_panics_on_mutations("gff", TEST_GFF, read_gff_from_bytes);
}

#[test]
fn erf_parser_handles_mutation_campaign_without_panics() {
    assert_parser_no_panics_on_mutations("erf", TEST_ERF, read_erf_from_bytes);
}

#[test]
fn rim_parser_handles_mutation_campaign_without_panics() {
    assert_parser_no_panics_on_mutations("rim", TEST_RIM, read_rim_from_bytes);
}

#[test]
fn key_parser_handles_mutation_campaign_without_panics() {
    let seed = synthetic_key_seed();
    assert_parser_no_panics_on_mutations("key", &seed, read_key_from_bytes);
}

#[test]
fn bif_parser_handles_mutation_campaign_without_panics() {
    let seed = synthetic_bif_seed();
    assert_parser_no_panics_on_mutations("bif", &seed, read_bif_from_bytes);
}

#[test]
fn tpc_parser_handles_mutation_campaign_without_panics() {
    let seed = synthetic_tpc_seed();
    assert_parser_no_panics_on_mutations("tpc", &seed, read_tpc_from_bytes);
}

#[test]
fn dds_parser_handles_mutation_campaign_without_panics() {
    let seed = synthetic_dds_seed();
    assert_parser_no_panics_on_mutations("dds", &seed, read_dds_from_bytes);
}

#[test]
fn tga_parser_handles_mutation_campaign_without_panics() {
    assert_parser_no_panics_on_mutations("tga", TEST_TGA, read_tga_from_bytes);
}

#[test]
fn tlk_parser_handles_mutation_campaign_without_panics() {
    assert_parser_no_panics_on_mutations("tlk", TEST_TLK, read_tlk_from_bytes);
}

#[test]
fn twoda_parser_handles_mutation_campaign_without_panics() {
    assert_parser_no_panics_on_mutations("twoda", TEST_2DA, read_twoda_from_bytes);
}
