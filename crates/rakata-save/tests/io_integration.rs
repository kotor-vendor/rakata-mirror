//! Integration tests for save read/write flows.

use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_formats::{
    read_gff_from_bytes, read_save_archive_from_bytes, write_gff_to_vec, write_save_archive_to_vec,
    write_tga_to_vec, Erf, ErfFileType, Gff, GffField, GffLocalizedString, GffStruct, GffValue,
    Tga,
};

use rakata_formats::gff::GffLabel;
use rakata_formats::gff_label;
use rakata_save::{
    open_save, save_in_place_with_backup, validate_k1_save, AvailableNpcModel, CharacterModel,
    JournalEntryModel, PartyMemberModel, SaveEditorError,
};

const REAL_SAVE_FIXTURE_ENV: &str = "KOTOR_SAVE_REAL_FIXTURE_DIR";
const DEFAULT_REAL_SAVE_FIXTURE_DIR: &str = "";

#[test]
fn gff_extraction_missing_optional_fields_is_supported() {
    let save_path = write_fixture_save(false, None).expect("fixture save should write");
    let opened = open_save(&save_path).expect("save should open");

    assert_eq!(opened.model.nfo.pc_name, None);
    assert_eq!(opened.model.globals.numbers.len(), 2);
    assert_eq!(opened.model.globals.booleans.len(), 3);
    cleanup_file(&save_path);
}

#[test]
fn validate_k1_save_reports_clean_fixture_as_non_error() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let report = validate_k1_save(&save_path).expect("validation should run");
    assert!(!report.has_errors());
    cleanup_file(&save_path);
}

#[test]
fn gff_extraction_invalid_required_field_type_returns_structured_error() {
    let save_path = write_fixture_save(true, Some(("PT_GOLD", GffValue::String("bad".into()))))
        .expect("fixture save should write");
    let error = open_save(&save_path).expect_err("open must fail");
    assert!(matches!(
        error,
        SaveEditorError::InvalidFieldType {
            resource: "partytable",
            field: "PT_GOLD",
            ..
        }
    ));
    cleanup_file(&save_path);
}

#[test]
fn write_mapping_uses_expected_gff_field_types() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let mut opened = open_save(&save_path).expect("save should open");

    opened.model.nfo.cheat_used = false;
    opened.model.party.cheat_used = true;
    opened.model.nfo.time_played = 123_456;
    opened.model.party.credits = 987_654;
    opened.model.party.party_xp = 42;
    let _backup = save_in_place_with_backup(&mut opened).expect("save should succeed");

    let nfo = parse_sidecar_gff(&save_path, "savenfo.res");
    let globals = parse_sidecar_gff(&save_path, "globalvars.res");
    let party = parse_sidecar_gff(&save_path, "partytable.res");

    assert!(matches!(
        nfo.root.field("CHEATUSED"),
        Some(GffValue::UInt8(1))
    ));
    assert!(matches!(
        party.root.field("PT_CHEAT_USED"),
        Some(GffValue::UInt8(1))
    ));
    assert!(matches!(
        nfo.root.field("TIMEPLAYED"),
        Some(GffValue::UInt32(123_456))
    ));
    assert!(matches!(
        party.root.field("PT_GOLD"),
        Some(GffValue::UInt32(987_654))
    ));
    assert!(matches!(
        party.root.field("PT_XP_POOL"),
        Some(GffValue::Int32(42))
    ));
    assert!(matches!(
        globals.root.field("ValBoolean"),
        Some(GffValue::Binary(_))
    ));
    cleanup_file(&save_path);
}

#[test]
fn save_syncs_savenfo_cheatused_from_partytable_cheat_flag() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let mut opened = open_save(&save_path).expect("save should open");

    opened.model.nfo.cheat_used = true;
    opened.model.party.cheat_used = false;
    save_in_place_with_backup(&mut opened).expect("save should succeed");

    assert!(!opened.model.nfo.cheat_used);
    assert!(!opened.model.party.cheat_used);

    let nfo = parse_sidecar_gff(&save_path, "savenfo.res");
    let party = parse_sidecar_gff(&save_path, "partytable.res");
    assert!(matches!(
        nfo.root.field("CHEATUSED"),
        Some(GffValue::UInt8(0))
    ));
    assert!(matches!(
        party.root.field("PT_CHEAT_USED"),
        Some(GffValue::UInt8(0))
    ));

    cleanup_file(&save_path);
}

#[test]
fn archive_patch_only_changes_target_resources() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let original_bytes = std::fs::read(&save_path).expect("save must be readable");
    let original_archive =
        read_save_archive_from_bytes(&original_bytes).expect("archive should parse");
    let original_inventory = resource_bytes(&original_archive, "inventory");

    let mut opened = open_save(&save_path).expect("save should open");
    opened.model.nfo.save_name = "Changed Name".into();
    save_in_place_with_backup(&mut opened).expect("save should succeed");

    let updated_bytes = std::fs::read(&save_path).expect("save must be readable");
    let updated_archive =
        read_save_archive_from_bytes(&updated_bytes).expect("archive should parse");
    let updated_inventory = resource_bytes(&updated_archive, "inventory");

    assert_eq!(original_inventory, updated_inventory);
    cleanup_file(&save_path);
}

#[test]
fn backup_file_is_created_before_overwrite() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let original_bytes = std::fs::read(&save_path).expect("save must be readable");
    let mut opened = open_save(&save_path).expect("save should open");
    opened.model.nfo.save_name = "Backup Check".into();

    let backup_path = save_in_place_with_backup(&mut opened).expect("save should succeed");
    assert!(backup_path.exists());
    let backup_savegame = fs::read(find_case_insensitive_file(&backup_path, "savegame.sav"))
        .expect("backup savegame should be readable");
    assert_eq!(backup_savegame, original_bytes);
    cleanup_file(&save_path);
}

#[test]
fn roundtrip_smoke_reopen_observes_persisted_values() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let mut opened = open_save(&save_path).expect("save should open");
    opened.model.nfo.save_name = "RoundtripName".into();
    opened.model.party.credits = 777;
    opened.model.party.party_xp = -123;
    save_in_place_with_backup(&mut opened).expect("save should succeed");

    let reopened = open_save(&save_path).expect("save should open");
    assert_eq!(reopened.model.nfo.save_name, "RoundtripName");
    assert_eq!(reopened.model.party.credits, 777);
    assert_eq!(reopened.model.party.party_xp, -123);
    cleanup_file(&save_path);
}

#[test]
fn opens_split_save_directory_from_file_or_directory_path() {
    let save_dir = write_fixture_split_save().expect("split save fixture should write");
    let savegame_path = save_dir.join("SAVEGAME.sav");
    let savenfo_path = save_dir.join("savenfo.res");

    let opened_from_file = open_save(&savegame_path).expect("split save should open by file");
    assert_eq!(opened_from_file.model.nfo.save_name, "TestSave");
    assert_eq!(opened_from_file.model.party.credits, 1500);

    let opened_from_dir = open_save(&save_dir).expect("split save should open by directory");
    assert_eq!(opened_from_dir.model.nfo.save_name, "TestSave");
    assert_eq!(opened_from_dir.model.party.credits, 1500);

    let opened_from_sidecar =
        open_save(&savenfo_path).expect("split save should open by sidecar .res file");
    assert_eq!(opened_from_sidecar.model.nfo.save_name, "TestSave");
    assert_eq!(opened_from_sidecar.model.party.credits, 1500);

    cleanup_dir(&save_dir);
}

#[test]
fn saves_split_save_directory_and_creates_backup_directory() {
    let save_dir = write_fixture_split_save().expect("split save fixture should write");
    let savegame_path = save_dir.join("SAVEGAME.sav");
    let original_savegame = fs::read(&savegame_path).expect("savegame should be readable");

    let mut opened = open_save(&savegame_path).expect("split save should open");
    opened.model.nfo.save_name = "DirSaveChanged".into();
    opened.model.party.credits = 31415;
    let backup_path = save_in_place_with_backup(&mut opened).expect("save should succeed");

    assert!(backup_path.is_dir());
    assert!(contains_case_insensitive_file(&backup_path, "savegame.sav"));
    assert!(contains_case_insensitive_file(&backup_path, "savenfo.res"));
    assert!(contains_case_insensitive_file(
        &backup_path,
        "partytable.res"
    ));
    assert!(contains_case_insensitive_file(
        &backup_path,
        "globalvars.res"
    ));
    assert!(contains_case_insensitive_file(&backup_path, "screen.tga"));

    let backup_savegame = fs::read(find_case_insensitive_file(&backup_path, "savegame.sav"))
        .expect("backup savegame should be readable");
    assert_eq!(backup_savegame, original_savegame);

    let reopened = open_save(&savegame_path).expect("split save should reopen");
    assert_eq!(reopened.model.nfo.save_name, "DirSaveChanged");
    assert_eq!(reopened.model.party.credits, 31415);

    let current_savegame = fs::read(&savegame_path).expect("savegame should be readable");
    assert_eq!(current_savegame, original_savegame);

    cleanup_dir(&save_dir);
}

#[test]
fn split_save_keeps_missing_pcname_and_loads_screen_tga() {
    let save_dir = write_fixture_split_save_missing_pcname().expect("fixture should write");
    let savegame_path = save_dir.join("SAVEGAME.sav");

    let opened = open_save(&savegame_path).expect("split save should open");
    assert_eq!(opened.model.nfo.pc_name, None);
    assert!(opened.screenshot.is_some());
    let screenshot = opened.screenshot.expect("screenshot should exist");
    assert_eq!(screenshot.width, 2);
    assert_eq!(screenshot.height, 2);
    assert_eq!(screenshot.rgba_pixels.len(), 16);

    cleanup_dir(&save_dir);
}

#[test]
fn door_parsing_prefers_typed_git_matching_module_resref() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let bytes = fs::read(&save_path).expect("save should be readable");
    let mut archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");

    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let wrong_git_bytes =
        fs::read(fixture_dir.join("test.git")).expect("wrong git fixture should be readable");
    let right_git_bytes = fs::read(fixture_dir.join("k1_same_git_test.git"))
        .expect("right git fixture should be readable");

    let mut module_archive = Erf::new(ErfFileType::Mod);
    module_archive.push_resource(
        ResRef::new("wrong").expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Gff),
        wrong_git_bytes,
    );
    module_archive.push_resource(
        ResRef::new("tar_m03aa").expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Git),
        right_git_bytes,
    );
    let module_bytes =
        write_save_archive_to_vec(&module_archive).expect("module archive should serialize");
    let module_parsed =
        read_save_archive_from_bytes(&module_bytes).expect("module archive should parse");
    let typed_git = module_parsed
        .resources
        .iter()
        .find(|resource| {
            resource.resref.as_bytes() == b"tar_m03aa"
                && resource.resource_type.known_type() == Some(ResourceType::Git)
        })
        .expect("typed git resource should exist");
    let typed_git_gff = read_gff_from_bytes(&typed_git.data).expect("typed git gff should parse");
    assert!(matches!(
        typed_git_gff.root.field("Door List"),
        Some(GffValue::List(values)) if !values.is_empty()
    ));

    archive.push_resource(
        ResRef::new("tar_m03aa").expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Mod),
        module_bytes,
    );

    let save_bytes = write_save_archive_to_vec(&archive).expect("save archive should serialize");
    fs::write(&save_path, save_bytes).expect("save file should write");

    let opened = open_save(&save_path).expect("save should open");
    assert_eq!(opened.model.nfo.last_module, "tar_m03aa");
    assert!(!opened.model.doors.is_empty());
    assert_eq!(opened.model.doors[0].tag, "ldr_static");

    cleanup_file(&save_path);
}

#[test]
fn door_parsing_accepts_area_resref_git_for_prefixed_module_name() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let bytes = fs::read(&save_path).expect("save should be readable");
    let mut archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");

    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let git_bytes =
        fs::read(fixture_dir.join("k1_same_git_test.git")).expect("git fixture should be readable");

    let mut module_archive = Erf::new(ErfFileType::Mod);
    module_archive.push_resource(
        ResRef::new("m03aa").expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Git),
        git_bytes,
    );
    let module_bytes =
        write_save_archive_to_vec(&module_archive).expect("module archive should serialize");

    archive.push_resource(
        ResRef::new("tar_m03aa").expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Mod),
        module_bytes,
    );

    let save_bytes = write_save_archive_to_vec(&archive).expect("save archive should serialize");
    fs::write(&save_path, save_bytes).expect("save file should write");

    let opened = open_save(&save_path).expect("save should open");
    assert_eq!(opened.model.nfo.last_module, "tar_m03aa");
    assert!(!opened.model.doors.is_empty());
    assert_eq!(opened.model.doors[0].tag, "ldr_static");

    cleanup_file(&save_path);
}

#[test]
fn parses_primary_module_leader_and_tracks_player_list_index() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    inject_module_with_player_list(
        &save_path,
        "tar_m03aa",
        &[
            ("WrongLeader", "WrongName", false),
            ("RealLeader", "RealName", true),
        ],
    );

    let opened = open_save(&save_path).expect("save should open");
    let leader = opened
        .model
        .characters
        .first()
        .expect("leader should exist");
    assert_eq!(leader.source, "leader:tar_m03aa");
    assert_eq!(leader.leader_list_index, Some(1));
    assert_eq!(leader.tag, "RealLeader");
    assert_eq!(leader.first_name, "RealName");

    cleanup_file(&save_path);
}

#[test]
fn save_updates_indexed_module_leader_entry() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    inject_module_with_player_list(
        &save_path,
        "tar_m03aa",
        &[
            ("WrongLeader", "WrongName", false),
            ("RealLeader", "RealName", true),
        ],
    );

    let mut opened = open_save(&save_path).expect("save should open");
    let leader = opened
        .model
        .characters
        .first_mut()
        .expect("leader should exist");
    assert_eq!(leader.leader_list_index, Some(1));
    leader.tag = "EditedLeader".into();
    leader.first_name = "EditedName".into();
    save_in_place_with_backup(&mut opened).expect("save should succeed");

    let module_ifo = parse_module_ifo_gff(&save_path, "tar_m03aa");
    let list = match module_ifo.root.field("Mod_PlayerList") {
        Some(GffValue::List(list)) => list,
        _ => panic!("module.ifo missing Mod_PlayerList"),
    };
    assert_eq!(list.len(), 2);

    assert!(matches!(
        list[0].field("Tag"),
        Some(GffValue::String(tag)) if tag == "WrongLeader"
    ));
    assert_eq!(
        read_text_field(&list[0], "FirstName").as_deref(),
        Some("WrongName")
    );

    assert!(matches!(
        list[1].field("Tag"),
        Some(GffValue::String(tag)) if tag == "EditedLeader"
    ));
    assert_eq!(
        read_text_field(&list[1], "FirstName").as_deref(),
        Some("EditedName")
    );

    cleanup_file(&save_path);
}

#[test]
fn save_rejects_out_of_range_module_leader_index() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    inject_module_with_player_list(
        &save_path,
        "tar_m03aa",
        &[("LeaderA", "NameA", true), ("LeaderB", "NameB", false)],
    );

    let mut opened = open_save(&save_path).expect("save should open");
    if let Some(leader) = opened.model.characters.first_mut() {
        leader.leader_list_index = Some(5);
    } else {
        opened.model.characters.push(CharacterModel {
            source: "leader:tar_m03aa".into(),
            leader_list_index: Some(5),
            tag: "OnlyLeader".into(),
            first_name: "OnlyName".into(),
        });
    }
    let error = save_in_place_with_backup(&mut opened).expect_err("save should fail");
    assert!(
        matches!(
            error,
            SaveEditorError::LeaderListIndexOutOfRange {
                resource: "module.ifo",
                index: 5,
                len: 2,
            }
        ),
        "actual error: {error:?}"
    );

    cleanup_file(&save_path);
}

#[test]
fn falls_back_to_pifo_leader_when_last_module_save_is_missing() {
    let Some(save_path) =
        write_fixture_save_with_real_pifo_fallback().expect("fixture setup should succeed")
    else {
        eprintln!("skipping: real save fixture not available or missing `pifo` player list");
        return;
    };
    let bytes = fs::read(&save_path).expect("save should be readable");
    let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
    let pifo = parse_resource_gff(&archive, "pifo");
    let has_player_list = matches!(
        pifo.root.field("Mod_PlayerList"),
        Some(GffValue::List(values)) if !values.is_empty()
    ) || matches!(
        pifo.root.field("PlayerList"),
        Some(GffValue::List(values)) if !values.is_empty()
    );
    assert!(has_player_list, "pifo missing non-empty player list");
    let opened = open_save(&save_path).expect("save should open");

    let leader = opened
        .model
        .characters
        .first()
        .expect("leader should exist");
    assert_eq!(leader.source, "leader:pifo");
    let leader_index = leader.leader_list_index.unwrap_or(0);
    let list = match pifo.root.field("Mod_PlayerList") {
        Some(GffValue::List(list)) => list,
        _ => match pifo.root.field("PlayerList") {
            Some(GffValue::List(list)) => list,
            _ => panic!("pifo missing Mod_PlayerList/PlayerList"),
        },
    };
    let pifo_leader = &list[leader_index];
    let pifo_tag = match pifo_leader.field("Tag") {
        Some(GffValue::String(tag)) => tag.clone(),
        _ => String::new(),
    };
    let pifo_first_name = read_text_field(pifo_leader, "FirstName").unwrap_or_default();
    assert_eq!(leader.tag, pifo_tag);
    assert_eq!(leader.first_name, pifo_first_name);

    cleanup_file(&save_path);
}

#[test]
fn save_updates_pifo_leader_when_source_is_pifo() {
    let Some(save_path) =
        write_fixture_save_with_real_pifo_fallback().expect("fixture setup should succeed")
    else {
        eprintln!("skipping: real save fixture not available or missing `pifo` player list");
        return;
    };
    let bytes = fs::read(&save_path).expect("save should be readable");
    let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
    let pifo = parse_resource_gff(&archive, "pifo");
    let has_player_list = matches!(
        pifo.root.field("Mod_PlayerList"),
        Some(GffValue::List(values)) if !values.is_empty()
    ) || matches!(
        pifo.root.field("PlayerList"),
        Some(GffValue::List(values)) if !values.is_empty()
    );
    assert!(has_player_list, "pifo missing non-empty player list");
    let mut opened = open_save(&save_path).expect("save should open");
    {
        let leader = opened
            .model
            .characters
            .first_mut()
            .expect("leader should exist");
        leader.tag = "EditedPifoTag".into();
        leader.first_name = "EditedPifoName".into();
    }
    let target_index = opened
        .model
        .characters
        .first()
        .and_then(|leader| leader.leader_list_index)
        .unwrap_or(0);
    save_in_place_with_backup(&mut opened).expect("save should succeed");

    let bytes = fs::read(&save_path).expect("save should be readable");
    let archive = read_save_archive_from_bytes(&bytes).expect("archive should parse");
    let pifo = parse_resource_gff(&archive, "pifo");
    let list = match pifo.root.field("Mod_PlayerList") {
        Some(GffValue::List(list)) => list,
        _ => match pifo.root.field("PlayerList") {
            Some(GffValue::List(list)) => list,
            _ => panic!("pifo missing Mod_PlayerList/PlayerList"),
        },
    };
    let leader = &list[target_index];
    assert!(matches!(
        leader.field("Tag"),
        Some(GffValue::String(tag)) if tag == "EditedPifoTag"
    ));
    let first_name = read_text_field(leader, "FirstName");
    assert_eq!(first_name.as_deref(), Some("EditedPifoName"));

    cleanup_file(&save_path);
}

#[test]
fn globals_roundtrip_writes_bitpacked_boolean_values() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let mut opened = open_save(&save_path).expect("save should open");
    opened.model.globals.numbers[0].value = 9;
    opened.model.globals.booleans[1].value = true;
    opened.model.globals.booleans[2].value = false;
    save_in_place_with_backup(&mut opened).expect("save should succeed");

    let globals = parse_sidecar_gff(&save_path, "globalvars.res");
    assert!(matches!(
        globals.root.field("ValNumber"),
        Some(GffValue::Binary(values)) if values.as_slice() == [9, 17]
    ));
    assert!(matches!(
        globals.root.field("ValBoolean"),
        Some(GffValue::Binary(values)) if values.as_slice() == [0b1100_0000]
    ));

    cleanup_file(&save_path);
}

#[test]
fn partytable_roundtrip_syncs_member_count_and_lists() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let mut opened = open_save(&save_path).expect("save should open");

    opened.model.party.members.push(PartyMemberModel {
        member_id: 2,
        is_leader: false,
    });
    opened.model.party.available_npcs.push(AvailableNpcModel {
        npc_available: true,
        npc_selectable: true,
    });
    opened.model.party.journal_entries.push(JournalEntryModel {
        plot_id: "tar02".into(),
        state: 30,
        date: 111,
        time: 222,
    });
    save_in_place_with_backup(&mut opened).expect("save should succeed");

    let party = parse_sidecar_gff(&save_path, "partytable.res");

    assert!(matches!(
        party.root.field("PT_NUM_MEMBERS"),
        Some(GffValue::UInt8(3))
    ));
    assert!(matches!(
        party.root.field("PT_MEMBERS"),
        Some(GffValue::List(values)) if values.len() == 3
    ));
    assert!(matches!(
        party.root.field("PT_AVAIL_NPCS"),
        Some(GffValue::List(values)) if values.len() == 9
    ));
    assert!(matches!(
        party.root.field("JNL_Entries"),
        Some(GffValue::List(values)) if values.len() == 2
    ));

    cleanup_file(&save_path);
}

#[test]
fn partytable_read_clamps_members_to_declared_member_count() {
    let save_path = write_fixture_save(true, None).expect("fixture save should write");
    let mut party = parse_sidecar_gff(&save_path, "partytable.res");
    for field in &mut party.root.fields {
        if field.label == "PT_NUM_MEMBERS" {
            field.value = GffValue::UInt8(1);
        }
    }
    let party_bytes = write_gff_to_vec(&party).expect("party gff serialization should succeed");
    let save_dir = save_path
        .parent()
        .expect("savegame path should have a parent directory");
    fs::write(save_dir.join("partytable.res"), party_bytes)
        .expect("party sidecar should be writable");

    let opened = open_save(&save_path).expect("save should open");
    assert_eq!(opened.model.party.members.len(), 1);

    cleanup_file(&save_path);
}

fn parse_resource_gff(archive: &Erf, resref: &str) -> Gff {
    let bytes = resource_bytes(archive, resref);
    rakata_formats::read_gff_from_bytes(&bytes).expect("resource gff should parse")
}

fn parse_module_ifo_gff(savegame_path: &Path, module_resref: &str) -> Gff {
    let save_bytes = fs::read(savegame_path).expect("savegame should be readable");
    let archive = read_save_archive_from_bytes(&save_bytes).expect("save archive should parse");
    let module_bytes = resource_bytes(&archive, module_resref);
    let module_archive =
        read_save_archive_from_bytes(&module_bytes).expect("module archive should parse");
    let module_ifo = module_archive
        .resources
        .iter()
        .find(|resource| {
            resource.resource_type.known_type() == Some(ResourceType::Ifo)
                && resource.resref.as_bytes() == b"module"
        })
        .or_else(|| {
            module_archive
                .resources
                .iter()
                .find(|resource| resource.resref.as_bytes() == b"module")
        })
        .expect("module archive should contain module.ifo");
    read_gff_from_bytes(&module_ifo.data).expect("module.ifo should parse")
}

fn parse_sidecar_gff(savegame_path: &Path, filename: &str) -> Gff {
    let save_dir = savegame_path
        .parent()
        .expect("savegame path should have a parent directory");
    let sidecar_path = find_case_insensitive_file(save_dir, filename);
    let bytes = fs::read(sidecar_path).expect("sidecar file should be readable");
    read_gff_from_bytes(&bytes).expect("sidecar gff should parse")
}

fn resource_bytes(archive: &Erf, resref: &str) -> Vec<u8> {
    let needle = resref.to_ascii_lowercase();
    archive
        .resources
        .iter()
        .find(|resource| resource.resref.as_bytes() == needle.as_bytes())
        .map(|resource| resource.data.clone())
        .expect("resource should exist")
}

fn inject_module_with_player_list(
    savegame_path: &Path,
    module_resref: &str,
    players: &[(&str, &str, bool)],
) {
    let save_bytes = fs::read(savegame_path).expect("save file should be readable");
    let mut archive = read_save_archive_from_bytes(&save_bytes).expect("archive should parse");

    let mut module_archive = Erf::new(ErfFileType::Mod);
    let player_list = players
        .iter()
        .map(|(tag, first_name, is_primary)| {
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("Tag", GffValue::String((*tag).to_string())),
                    gff_field("FirstName", GffValue::String((*first_name).to_string())),
                    gff_field("Mod_IsPrimaryPlr", GffValue::UInt8(u8::from(*is_primary))),
                ],
            )
        })
        .collect::<Vec<_>>();
    let module_ifo = Gff::generic(GffStruct::with_fields(
        -1,
        vec![gff_field("Mod_PlayerList", GffValue::List(player_list))],
    ));
    module_archive.push_resource(
        ResRef::new("module").expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Ifo),
        write_gff_to_vec(&module_ifo).expect("module.ifo should serialize"),
    );

    archive.push_resource(
        ResRef::new(module_resref).expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Mod),
        write_save_archive_to_vec(&module_archive).expect("module archive should serialize"),
    );

    let patched_save = write_save_archive_to_vec(&archive).expect("save archive should serialize");
    fs::write(savegame_path, patched_save).expect("patched savegame should be writable");
}

fn write_fixture_save(
    include_pc_name: bool,
    party_override: Option<(&'static str, GffValue)>,
) -> Result<PathBuf, SaveEditorError> {
    let mut nfo_root = GffStruct::new(-1);
    nfo_root.push_field(
        gff_label!("SAVEGAMENAME"),
        GffValue::String("TestSave".into()),
    );
    if include_pc_name {
        nfo_root.push_field(gff_label!("PCNAME"), GffValue::String("Player".into()));
    }
    nfo_root.push_field(gff_label!("AREANAME"), GffValue::String("Taris".into()));
    nfo_root.push_field(
        gff_label!("LASTMODULE"),
        GffValue::String("tar_m03aa".into()),
    );
    nfo_root.push_field(gff_label!("CHEATUSED"), GffValue::UInt8(0));
    nfo_root.push_field(gff_label!("TIMEPLAYED"), GffValue::UInt32(1000));
    let nfo_gff = Gff::generic(nfo_root);

    let mut party_root = GffStruct::new(-1);
    party_root.push_field(gff_label!("PT_GOLD"), GffValue::UInt32(1500));
    party_root.push_field(gff_label!("PT_XP_POOL"), GffValue::Int32(22));
    party_root.push_field(gff_label!("PT_CHEAT_USED"), GffValue::UInt8(0));
    if let Some((field, value)) = party_override {
        if let Some(existing) = party_root.fields.iter_mut().find(|f| f.label == field) {
            existing.value = value;
        } else {
            party_root.push_field(GffLabel::from_static(field), value);
        }
    }
    party_root.push_field(
        gff_label!("PT_MEMBERS"),
        GffValue::List(vec![
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_MEMBER_ID", GffValue::Int32(0)),
                    gff_field("PT_IS_LEADER", GffValue::UInt8(1)),
                ],
            ),
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_MEMBER_ID", GffValue::Int32(1)),
                    gff_field("PT_IS_LEADER", GffValue::UInt8(0)),
                ],
            ),
        ]),
    );
    party_root.push_field(gff_label!("PT_NUM_MEMBERS"), GffValue::UInt8(2));
    party_root.push_field(
        gff_label!("PT_AVAIL_NPCS"),
        GffValue::List(vec![
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_NPC_AVAIL", GffValue::UInt8(1)),
                    gff_field("PT_NPC_SELECT", GffValue::UInt8(1)),
                ],
            ),
            GffStruct::with_fields(
                -1,
                vec![
                    gff_field("PT_NPC_AVAIL", GffValue::UInt8(1)),
                    gff_field("PT_NPC_SELECT", GffValue::UInt8(0)),
                ],
            ),
        ]),
    );
    party_root.push_field(
        gff_label!("JNL_Entries"),
        GffValue::List(vec![GffStruct::with_fields(
            -1,
            vec![
                gff_field("JNL_PlotID", GffValue::String("tat17".into())),
                gff_field("JNL_State", GffValue::Int32(20)),
                gff_field("JNL_Date", GffValue::UInt32(1_234)),
                gff_field("JNL_Time", GffValue::UInt32(5_678)),
            ],
        )]),
    );
    let party_gff = Gff::generic(party_root);

    let mut globals_root = GffStruct::new(-1);
    globals_root.push_field(
        gff_label!("CatNumber"),
        GffValue::List(vec![
            make_named_struct("K_CURRENT_PLANET"),
            make_named_struct("K_SUPERLEVEL"),
        ]),
    );
    globals_root.push_field(gff_label!("ValNumber"), GffValue::Binary(vec![2, 17]));
    globals_root.push_field(
        gff_label!("CatBoolean"),
        GffValue::List(vec![
            make_named_struct("K_TARIS_SITH_BASE"),
            make_named_struct("K_BASTILA_JOINED"),
            make_named_struct("K_STAR_FORGE_UNLOCKED"),
        ]),
    );
    globals_root.push_field(
        gff_label!("ValBoolean"),
        GffValue::Binary(vec![0b1010_0000]),
    );
    let globals_gff = Gff::generic(globals_root);

    let mut archive = Erf::new(ErfFileType::Mod);
    let gff_type = ResourceTypeCode::from(ResourceType::Gff);
    archive.push_resource(
        ResRef::new("inventory").expect("valid resref"),
        gff_type,
        write_gff_to_vec(&make_fixture_inventory_gff())
            .expect("inventory gff serialization should succeed"),
    );

    let save_dir = unique_temp_path("fixture-save");
    fs::create_dir_all(&save_dir).map_err(|source| SaveEditorError::Io {
        path: save_dir.clone(),
        source,
    })?;
    let savegame_path = save_dir.join("SAVEGAME.sav");
    let bytes = write_save_archive_to_vec(&archive).expect("save archive serialization");
    fs::write(&savegame_path, bytes).map_err(|source| SaveEditorError::Io {
        path: savegame_path.clone(),
        source,
    })?;
    fs::write(
        save_dir.join("savenfo.res"),
        write_gff_to_vec(&nfo_gff).expect("nfo gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("savenfo.res"),
        source,
    })?;
    fs::write(
        save_dir.join("globalvars.res"),
        write_gff_to_vec(&globals_gff).expect("globals gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("globalvars.res"),
        source,
    })?;
    fs::write(
        save_dir.join("partytable.res"),
        write_gff_to_vec(&party_gff).expect("party gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("partytable.res"),
        source,
    })?;
    Ok(savegame_path)
}

fn write_fixture_save_with_real_pifo_fallback() -> Result<Option<PathBuf>, SaveEditorError> {
    let Some(source_dir) = real_save_fixture_dir() else {
        return Ok(None);
    };
    if !contains_case_insensitive_file(&source_dir, "savegame.sav")
        || !contains_case_insensitive_file(&source_dir, "savenfo.res")
        || !contains_case_insensitive_file(&source_dir, "globalvars.res")
        || !contains_case_insensitive_file(&source_dir, "partytable.res")
    {
        return Ok(None);
    }

    let save_dir = unique_temp_path("fixture-pifo-real-save");
    fs::create_dir_all(&save_dir).map_err(|source| SaveEditorError::Io {
        path: save_dir.clone(),
        source,
    })?;

    let src_savegame = find_case_insensitive_file(&source_dir, "savegame.sav");
    let src_savenfo = find_case_insensitive_file(&source_dir, "savenfo.res");
    let src_globalvars = find_case_insensitive_file(&source_dir, "globalvars.res");
    let src_partytable = find_case_insensitive_file(&source_dir, "partytable.res");

    let dst_savegame = save_dir.join("SAVEGAME.sav");
    let dst_savenfo = save_dir.join("savenfo.res");
    let dst_globalvars = save_dir.join("globalvars.res");
    let dst_partytable = save_dir.join("partytable.res");

    fs::copy(&src_savegame, &dst_savegame).map_err(|source| SaveEditorError::Io {
        path: dst_savegame.clone(),
        source,
    })?;
    fs::copy(&src_savenfo, &dst_savenfo).map_err(|source| SaveEditorError::Io {
        path: dst_savenfo.clone(),
        source,
    })?;
    fs::copy(&src_globalvars, &dst_globalvars).map_err(|source| SaveEditorError::Io {
        path: dst_globalvars.clone(),
        source,
    })?;
    fs::copy(&src_partytable, &dst_partytable).map_err(|source| SaveEditorError::Io {
        path: dst_partytable.clone(),
        source,
    })?;

    if contains_case_insensitive_file(&source_dir, "screen.tga") {
        let src_screen = find_case_insensitive_file(&source_dir, "screen.tga");
        let dst_screen = save_dir.join("Screen.tga");
        fs::copy(&src_screen, &dst_screen).map_err(|source| SaveEditorError::Io {
            path: dst_screen,
            source,
        })?;
    }

    let savegame_bytes = fs::read(&dst_savegame).map_err(|source| SaveEditorError::Io {
        path: dst_savegame.clone(),
        source,
    })?;
    let archive = read_save_archive_from_bytes(&savegame_bytes)?;
    let Some(pifo_resource) = archive
        .resources
        .iter()
        .find(|resource| resource.resref.as_bytes() == b"pifo")
    else {
        cleanup_dir(&save_dir);
        return Ok(None);
    };
    let pifo_gff =
        read_gff_from_bytes(&pifo_resource.data).map_err(|source| SaveEditorError::GffParse {
            resource: "pifo",
            source,
        })?;
    let has_player_list = matches!(
        pifo_gff.root.field("Mod_PlayerList"),
        Some(GffValue::List(values)) if !values.is_empty()
    ) || matches!(
        pifo_gff.root.field("PlayerList"),
        Some(GffValue::List(values)) if !values.is_empty()
    );
    if !has_player_list {
        cleanup_dir(&save_dir);
        return Ok(None);
    }

    let savenfo_bytes = fs::read(&dst_savenfo).map_err(|source| SaveEditorError::Io {
        path: dst_savenfo.clone(),
        source,
    })?;
    let mut savenfo =
        read_gff_from_bytes(&savenfo_bytes).map_err(|source| SaveEditorError::GffParse {
            resource: "savenfo",
            source,
        })?;
    if let Some(field) = savenfo
        .root
        .fields
        .iter_mut()
        .find(|field| field.label.as_str().eq_ignore_ascii_case("LASTMODULE"))
    {
        field.value = GffValue::String("missing_module".into());
    } else {
        savenfo.root.push_field(
            gff_label!("LASTMODULE"),
            GffValue::String("missing_module".into()),
        );
    }
    let patched_savenfo =
        write_gff_to_vec(&savenfo).map_err(|source| SaveEditorError::GffWrite {
            resource: "savenfo",
            source,
        })?;
    fs::write(&dst_savenfo, patched_savenfo).map_err(|source| SaveEditorError::Io {
        path: dst_savenfo,
        source,
    })?;

    Ok(Some(dst_savegame))
}

fn write_fixture_split_save() -> Result<PathBuf, SaveEditorError> {
    let save_dir = unique_temp_path("split-save");
    fs::create_dir_all(&save_dir).map_err(|source| SaveEditorError::Io {
        path: save_dir.clone(),
        source,
    })?;

    let mut nfo_root = GffStruct::new(-1);
    nfo_root.push_field(
        gff_label!("SAVEGAMENAME"),
        GffValue::String("TestSave".into()),
    );
    nfo_root.push_field(gff_label!("PCNAME"), GffValue::String("Player".into()));
    nfo_root.push_field(gff_label!("AREANAME"), GffValue::String("Taris".into()));
    nfo_root.push_field(
        gff_label!("LASTMODULE"),
        GffValue::String("tar_m03aa".into()),
    );
    nfo_root.push_field(gff_label!("CHEATUSED"), GffValue::UInt8(0));
    nfo_root.push_field(gff_label!("TIMEPLAYED"), GffValue::UInt32(1000));
    let nfo_gff = Gff::generic(nfo_root);

    let mut party_root = GffStruct::new(-1);
    party_root.push_field(gff_label!("PT_GOLD"), GffValue::UInt32(1500));
    party_root.push_field(gff_label!("PT_XP_POOL"), GffValue::Int32(22));
    party_root.push_field(gff_label!("PT_CHEAT_USED"), GffValue::UInt8(0));
    party_root.push_field(
        gff_label!("PT_MEMBERS"),
        GffValue::List(vec![GffStruct::with_fields(
            -1,
            vec![
                gff_field("PT_MEMBER_ID", GffValue::Int32(0)),
                gff_field("PT_IS_LEADER", GffValue::UInt8(1)),
            ],
        )]),
    );
    party_root.push_field(gff_label!("PT_NUM_MEMBERS"), GffValue::UInt8(1));
    party_root.push_field(
        gff_label!("PT_AVAIL_NPCS"),
        GffValue::List(vec![GffStruct::with_fields(
            -1,
            vec![
                gff_field("PT_NPC_AVAIL", GffValue::UInt8(1)),
                gff_field("PT_NPC_SELECT", GffValue::UInt8(1)),
            ],
        )]),
    );
    party_root.push_field(gff_label!("JNL_Entries"), GffValue::List(vec![]));
    let party_gff = Gff::generic(party_root);

    let mut globals_root = GffStruct::new(-1);
    globals_root.push_field(
        gff_label!("CatNumber"),
        GffValue::List(vec![make_named_struct("K_CURRENT_PLANET")]),
    );
    globals_root.push_field(gff_label!("ValNumber"), GffValue::Binary(vec![1]));
    globals_root.push_field(
        gff_label!("CatBoolean"),
        GffValue::List(vec![make_named_struct("K_TUTORIAL_DONE")]),
    );
    globals_root.push_field(
        gff_label!("ValBoolean"),
        GffValue::Binary(vec![0b1000_0000]),
    );
    let globals_gff = Gff::generic(globals_root);

    let mut archive = Erf::new(ErfFileType::Mod);
    let gff_type = ResourceTypeCode::from(ResourceType::Gff);
    archive.push_resource(
        ResRef::new("inventory").expect("valid resref"),
        gff_type,
        write_gff_to_vec(&make_fixture_inventory_gff())
            .expect("inventory gff serialization should succeed"),
    );
    archive.push_resource(
        ResRef::new("availnpc0").expect("valid resref"),
        gff_type,
        b"npc".to_vec(),
    );

    let savegame_bytes = write_save_archive_to_vec(&archive).expect("save archive serialization");
    fs::write(save_dir.join("SAVEGAME.sav"), savegame_bytes).map_err(|source| {
        SaveEditorError::Io {
            path: save_dir.join("SAVEGAME.sav"),
            source,
        }
    })?;
    fs::write(
        save_dir.join("savenfo.res"),
        write_gff_to_vec(&nfo_gff).expect("nfo gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("savenfo.res"),
        source,
    })?;
    fs::write(
        save_dir.join("PARTYTABLE.res"),
        write_gff_to_vec(&party_gff).expect("party gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("PARTYTABLE.res"),
        source,
    })?;
    fs::write(
        save_dir.join("GLOBALVARS.res"),
        write_gff_to_vec(&globals_gff).expect("globals gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("GLOBALVARS.res"),
        source,
    })?;
    write_fixture_screen_tga(&save_dir)?;

    Ok(save_dir)
}

fn write_fixture_split_save_missing_pcname() -> Result<PathBuf, SaveEditorError> {
    let save_dir = unique_temp_path("split-save-missing-pcname");
    fs::create_dir_all(&save_dir).map_err(|source| SaveEditorError::Io {
        path: save_dir.clone(),
        source,
    })?;

    let mut nfo_root = GffStruct::new(-1);
    nfo_root.push_field(
        gff_label!("SAVEGAMENAME"),
        GffValue::String("TestSave".into()),
    );
    nfo_root.push_field(gff_label!("AREANAME"), GffValue::String("Taris".into()));
    nfo_root.push_field(
        gff_label!("LASTMODULE"),
        GffValue::String("tar_m03aa".into()),
    );
    nfo_root.push_field(gff_label!("CHEATUSED"), GffValue::UInt8(0));
    nfo_root.push_field(gff_label!("TIMEPLAYED"), GffValue::UInt32(1000));
    let nfo_gff = Gff::generic(nfo_root);

    let mut party_root = GffStruct::new(-1);
    party_root.push_field(gff_label!("PT_GOLD"), GffValue::UInt32(1500));
    party_root.push_field(gff_label!("PT_XP_POOL"), GffValue::Int32(22));
    party_root.push_field(gff_label!("PT_CHEAT_USED"), GffValue::UInt8(0));
    party_root.push_field(gff_label!("PT_MEMBERS"), GffValue::List(vec![]));
    party_root.push_field(gff_label!("PT_NUM_MEMBERS"), GffValue::UInt8(0));
    party_root.push_field(gff_label!("PT_AVAIL_NPCS"), GffValue::List(vec![]));
    party_root.push_field(gff_label!("JNL_Entries"), GffValue::List(vec![]));
    let party_gff = Gff::generic(party_root);

    let mut pc_root = GffStruct::new(-1);
    pc_root.push_field(
        gff_label!("FirstName"),
        GffValue::String("FallbackHero".into()),
    );
    let pc_gff = Gff::generic(pc_root);

    let mut archive = Erf::new(ErfFileType::Mod);
    let gff_type = ResourceTypeCode::from(ResourceType::Gff);
    archive.push_resource(
        ResRef::new("inventory").expect("valid resref"),
        gff_type,
        write_gff_to_vec(&make_fixture_inventory_gff())
            .expect("inventory gff serialization should succeed"),
    );
    archive.push_resource(
        ResRef::new("pc").expect("valid resref"),
        ResourceTypeCode::from(ResourceType::Utc),
        write_gff_to_vec(&pc_gff).expect("pc gff serialization should succeed"),
    );

    let mut globals_root = GffStruct::new(-1);
    globals_root.push_field(gff_label!("CatNumber"), GffValue::List(vec![]));
    globals_root.push_field(gff_label!("ValNumber"), GffValue::Binary(vec![]));
    globals_root.push_field(gff_label!("CatBoolean"), GffValue::List(vec![]));
    globals_root.push_field(gff_label!("ValBoolean"), GffValue::Binary(vec![]));
    let globals_gff = Gff::generic(globals_root);

    let savegame_bytes = write_save_archive_to_vec(&archive).expect("save archive serialization");
    fs::write(save_dir.join("SAVEGAME.sav"), savegame_bytes).map_err(|source| {
        SaveEditorError::Io {
            path: save_dir.join("SAVEGAME.sav"),
            source,
        }
    })?;
    fs::write(
        save_dir.join("savenfo.res"),
        write_gff_to_vec(&nfo_gff).expect("nfo gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("savenfo.res"),
        source,
    })?;
    fs::write(
        save_dir.join("PARTYTABLE.res"),
        write_gff_to_vec(&party_gff).expect("party gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("PARTYTABLE.res"),
        source,
    })?;
    fs::write(
        save_dir.join("globalvars.res"),
        write_gff_to_vec(&globals_gff).expect("globals gff serialization should succeed"),
    )
    .map_err(|source| SaveEditorError::Io {
        path: save_dir.join("globalvars.res"),
        source,
    })?;
    write_fixture_screen_tga(&save_dir)?;

    Ok(save_dir)
}

fn write_fixture_screen_tga(save_dir: &Path) -> Result<(), SaveEditorError> {
    let tga = Tga::new_rgba(
        2,
        2,
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
    )
    .expect("tga should construct");
    let bytes = write_tga_to_vec(&tga).expect("tga should serialize");
    fs::write(save_dir.join("Screen.tga"), bytes).map_err(|source| SaveEditorError::Io {
        path: save_dir.join("Screen.tga"),
        source,
    })?;
    Ok(())
}

fn make_fixture_inventory_gff() -> Gff {
    Gff::generic(GffStruct::with_fields(
        -1,
        vec![gff_field("ItemList", GffValue::List(vec![]))],
    ))
}

fn gff_field(label: &'static str, value: GffValue) -> GffField {
    GffField {
        label: label.try_into().unwrap(),
        value,
    }
}

fn make_named_struct(name: &str) -> GffStruct {
    GffStruct::with_fields(
        -1,
        vec![gff_field("Name", GffValue::String(name.to_string()))],
    )
}

fn read_text_field(root: &GffStruct, field: &str) -> Option<String> {
    match root.field(field) {
        Some(GffValue::String(value)) => Some(value.clone()),
        Some(GffValue::LocalizedString(GffLocalizedString { substrings, .. })) => substrings
            .iter()
            .map(|entry| entry.text.trim())
            .find(|text| !text.is_empty())
            .map(ToOwned::to_owned),
        _ => None,
    }
}

fn unique_temp_path(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    env::temp_dir().join(format!(
        "rakata-saveeditor-{}-{}-{}-{name}",
        std::process::id(),
        nanos,
        sequence
    ))
}

fn real_save_fixture_dir() -> Option<PathBuf> {
    if let Ok(value) = env::var(REAL_SAVE_FIXTURE_ENV) {
        let path = PathBuf::from(value);
        if path.is_dir() {
            return Some(path);
        }
    }

    let default_path = PathBuf::from(DEFAULT_REAL_SAVE_FIXTURE_DIR);
    if default_path.is_dir() {
        return Some(default_path);
    }
    None
}

fn cleanup_file(path: &Path) {
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("savegame.sav"))
    {
        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
        return;
    }

    let _ = fs::remove_file(path);
    let pattern_prefix = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(parent) = path.parent() {
        let Ok(entries) = fs::read_dir(parent) else {
            return;
        };
        for entry in entries.flatten() {
            let filename = entry.file_name().to_string_lossy().into_owned();
            if filename.starts_with(&pattern_prefix) && filename.ends_with(".bak") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

fn cleanup_dir(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

fn contains_case_insensitive_file(directory: &Path, filename: &str) -> bool {
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().eq_ignore_ascii_case(filename) {
            return true;
        }
    }
    false
}

fn find_case_insensitive_file(directory: &Path, filename: &str) -> PathBuf {
    let entries = fs::read_dir(directory).expect("directory should be readable");
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case(filename) {
            return path;
        }
    }
    panic!("file `{filename}` not found in `{}`", directory.display());
}
