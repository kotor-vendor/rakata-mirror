use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use rakata_formats::{GffStruct, GffValue};
use rakata_generics::{Git, GitObjects};

/// The struct id each placement list's loader tests every element against.
///
/// An element's kind is not carried by a field. It is the GFF struct id on the
/// element record itself, and each list uses exactly one value, with no list
/// mixing ids and no id shared between lists. Taken from
/// `docs/src/formats/gff/git.md`, "Each object list has its own struct id".
///
/// **`CameraList` is absent on purpose, permanently.** The camera loader never
/// reads an element's struct id at all: it walks the list by position and
/// takes each field by label. So `14` is what vanilla writes and nothing
/// enforces it, and flagging a different value would report a problem the
/// engine does not have. That loader validates the list by a whole-list count
/// cap instead, which is a different mechanism and is already `GIT-002`.
///
/// **Hardcoding these does not collide with lint's mod-awareness principle.**
/// That principle is about table rows, which a mod can add to, so a row-count
/// bound has to come from the user's loaded 2DA. A struct id gate is compiled
/// into the engine and no mod can change what the loader compares against.
const PLACEMENT_LIST_IDS: [(&str, i32); 10] = [
    ("TriggerList", 1),
    ("Creature List", 4),
    ("WaypointList", 5),
    ("SoundList", 6),
    ("Encounter List", 7),
    ("Door List", 8),
    ("Placeable List", 9),
    ("StoreList", 11),
    ("AreaEffectList", 13),
    // Weaker than the other nine, and the coverage should not look uniform.
    // An unset struct id is also `0`, so this catches an element carrying some
    // other list's constant and cannot tell a correct item from a defaulted
    // one.
    ("List", 0),
];

/// A trigger's outline points are gated on their own constant.
const TRIGGER_GEOMETRY_ID: i32 = 3;

/// Phase 1 lint rules for `.git` (module instance) files.
///
/// Takes the raw `root` alongside the typed view because `GIT-007` checks
/// element struct ids, which do not survive `Git::from_gff`: a struct id is
/// the element record's own field rather than a value inside the struct, so
/// the typed view has nowhere to put it and does not keep it.
pub fn lint(git: &Git, root: &GffStruct) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // GIT-001: Weather Zeroing (Info). If not 0xFF / 0, it will be zeroed if interior.
    if git.current_weather != 0xFF || git.weather_started {
        diagnostics.push(LintDiagnostic {
            rule_id: "GIT-001",
            fields: vec![path("CurrentWeather"), path("WeatherStarted")],
            severity: Severity::Info,
            message: "If this is an interior area, the engine will forcibly override CurrentWeather to 0xFF and WeatherStarted to 0".into(),
        });
    }

    // GIT-002: Camera Array Bounds. 51 or more cameras triggers a load failure.
    if git.cameras.len() >= 51 {
        diagnostics.push(LintDiagnostic {
            rule_id: "GIT-002",
            fields: vec![path("CameraList")],
            severity: Severity::Error,
            message: "CameraList contains 51 or more entries, which triggers an immediate engine load failure".into(),
        });
    }

    if let Some(props) = &git.area_properties {
        // GIT-003: Stealth Clamping Constraint. Current XP clamped to Max XP.
        if props.stealth_xp_current > props.stealth_xp_max {
            diagnostics.push(LintDiagnostic {
                rule_id: "GIT-003",
                fields: vec![
                    path("AreaProperties.StealthXPCurrent"),
                    path("AreaProperties.StealthXPMax"),
                ],
                severity: Severity::Warning,
                message:
                    "StealthXPCurrent exceeds StealthXPMax; the engine will natively clamp this value"
                        .into(),
            });
        }

        // GIT-004: Volume Sub-Type Truncation. > 255 wraps to 8-bit byte.
        if props.ambient_snd_day_vol > 255 || props.ambient_snd_day_vol < 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "GIT-004",
                fields: vec![path("AreaProperties.AmbientSndDayVol")],
                severity: Severity::Warning,
                message: "AmbientSndDayVol exceeds 8-bit bounds (0-255); the engine will truncate and wrap this value".into(),
            });
        }

        if props.ambient_snd_nit_vol > 255 || props.ambient_snd_nit_vol < 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "GIT-004",
                fields: vec![path("AreaProperties.AmbientSndNitVol")],
                severity: Severity::Warning,
                message: "AmbientSndNitVol exceeds 8-bit bounds (0-255); the engine will truncate and wrap this value".into(),
            });
        }
    }

    // GIT-005: GeneratedType Truncation on sounds. Both forms of the list
    // carry the field, so unlike the template-resolution rules this one has
    // something to check in a savegame GIT too.
    // One finding carrying every sound that truncates, rather than one per
    // sound: it is one thing wrong with the file, and a caller wants to step
    // through where it shows up. The two arms repeat the predicate for the
    // same reason they did before, their element types differing.
    let generated_type_truncation: Vec<_> = match &git.sounds {
        GitObjects::Static(sounds) => sounds
            .iter()
            .enumerate()
            .filter(|(_, sound)| sound.common.generated_type > 255)
            .map(|(index, _)| at("SoundList[].GeneratedType", &[index]))
            .collect(),
        GitObjects::Saved(sounds) => sounds
            .iter()
            .enumerate()
            .filter(|(_, sound)| sound.common.generated_type > 255)
            .map(|(index, _)| at("SoundList[].GeneratedType", &[index]))
            .collect(),
    };
    if !generated_type_truncation.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "GIT-005",
            fields: generated_type_truncation,
            severity: Severity::Warning,
            message: "A sound's GeneratedType exceeds 255; the engine will truncate and wrap this value to an 8-bit byte on save".into(),
        });
    }

    diagnostics.extend(placement_struct_ids(root));

    diagnostics
}

/// **GIT-007 (Placement Struct Id):** errors when a placement element's struct
/// id is not the constant its list's loader tests against.
///
/// Every one of the ten loaders has the same shape: compare the element's id
/// against a single constant, and where it differs skip the element and move
/// to the next index. Silently. No default, no diagnostic, no failure, and no
/// dispatch on the value either, so a wrong id never builds a different kind
/// of object. It builds nothing, and the object is simply not in the area with
/// nothing anywhere saying why.
///
/// The realistic mistake this catches is a struct copied between lists: a door
/// placement pasted into `Placeable List` keeps `8`, and the placeable loader
/// drops it.
fn placement_struct_ids(root: &GffStruct) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    for (label, expected) in PLACEMENT_LIST_IDS {
        let Some(GffValue::List(elements)) = root.field(label) else {
            continue;
        };
        for (index, element) in elements.iter().enumerate() {
            if element.struct_id != expected {
                diagnostics.push(mismatch(
                    format!("{label}[{index}]"),
                    element.struct_id,
                    expected,
                ));
            }
        }
    }

    // A trigger's outline points are a nested list carrying their own
    // constant, so a walk over top-level lists alone would never reach them.
    if let Some(GffValue::List(triggers)) = root.field("TriggerList") {
        for (index, trigger) in triggers.iter().enumerate() {
            let Some(GffValue::List(points)) = trigger.field("Geometry") else {
                continue;
            };
            for (point, geometry) in points.iter().enumerate() {
                if geometry.struct_id != TRIGGER_GEOMETRY_ID {
                    diagnostics.push(mismatch(
                        format!("TriggerList[{index}].Geometry[{point}]"),
                        geometry.struct_id,
                        TRIGGER_GEOMETRY_ID,
                    ));
                }
            }
        }
    }

    diagnostics
}

/// Builds one `GIT-007` for an element whose struct id is not its list's.
fn mismatch(field: String, found: i32, expected: i32) -> LintDiagnostic {
    LintDiagnostic {
        rule_id: "GIT-007",
        fields: vec![path(&field)],
        severity: Severity::Error,
        message: format!(
            "element carries struct id {found}, but the engine tests every element of this list against {expected} and skips any that differs, so this object is silently left out of the area"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff::GffLabel;
    use rakata_formats::gff_label;

    use rakata_formats::read_gff_from_bytes;

    const TEST_GIT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.git"
    ));
    const SAME_GIT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/k1_same_git_test.git"
    ));

    fn elements(struct_ids: &[i32]) -> GffValue {
        GffValue::List(struct_ids.iter().map(|id| GffStruct::new(*id)).collect())
    }

    /// The struct ids `GIT-007` reports, as `field -> found id`.
    fn findings(root: &GffStruct) -> Vec<(String, String)> {
        placement_struct_ids(root)
            .into_iter()
            .map(|d| {
                (
                    d.fields
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                    d.message,
                )
            })
            .collect()
    }

    fn fields_only(root: &GffStruct) -> Vec<String> {
        placement_struct_ids(root)
            .into_iter()
            .flat_map(|d| d.fields)
            .map(|path| path.to_string())
            .collect()
    }

    #[test]
    fn every_list_is_checked_against_its_own_constant() {
        // A rule that checked one list and defaulted the rest would look
        // identical to a working one on a valid file, so build a root where
        // each list holds exactly one correct element and assert silence,
        // then one where each holds a wrong one and assert every list reports.
        let mut correct = GffStruct::new(-1);
        let mut wrong = GffStruct::new(-1);
        for (label, expected) in PLACEMENT_LIST_IDS {
            correct.push_field(GffLabel::from_static(label), elements(&[expected]));
            // 99 is no list's constant, so every entry is a real mismatch.
            wrong.push_field(GffLabel::from_static(label), elements(&[99]));
        }

        assert!(
            placement_struct_ids(&correct).is_empty(),
            "{:?}",
            findings(&correct)
        );

        let reported = fields_only(&wrong);
        for (label, _) in PLACEMENT_LIST_IDS {
            assert!(
                reported.contains(&format!("{label}[0]")),
                "{label} was not checked: {reported:?}"
            );
        }
        assert_eq!(reported.len(), PLACEMENT_LIST_IDS.len());
    }

    #[test]
    fn an_element_carrying_another_lists_constant_is_the_realistic_mistake() {
        // A door struct copied into the placeable list keeps 8 and the
        // placeable loader drops it.
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("Placeable List"), elements(&[9, 8, 9]));

        let found = placement_struct_ids(&root);
        assert_eq!(found.len(), 1, "{:?}", findings(&root));
        assert_eq!(found[0].rule_id, "GIT-007");
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(
            found[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Placeable List[1]".to_string()]
        );
        assert!(found[0].message.contains('8'), "{}", found[0].message);
        assert!(found[0].message.contains('9'), "{}", found[0].message);
    }

    #[test]
    fn a_triggers_nested_geometry_points_are_reached() {
        // Nested one level down, so a walk written for top-level lists misses
        // them while still passing every assertion above.
        let mut trigger = GffStruct::new(1);
        trigger.push_field(gff_label!("Geometry"), elements(&[3, 4, 3]));
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("TriggerList"), GffValue::List(vec![trigger]));

        assert_eq!(
            fields_only(&root),
            vec!["TriggerList[0].Geometry[1]".to_string()]
        );
    }

    #[test]
    fn the_camera_list_is_never_checked() {
        // Permanently out: the camera loader walks the list by position and
        // never reads an element's struct id, so any value here is a problem
        // the engine does not have.
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("CameraList"), elements(&[14, 0, 99]));

        assert!(placement_struct_ids(&root).is_empty());
    }

    #[test]
    fn an_unset_item_struct_id_cannot_be_told_from_a_correct_one() {
        // The item list's constant is 0, which is also what an unset struct id
        // holds. This pins the known weak spot rather than letting the
        // coverage read as uniform across the eleven checks.
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("List"), elements(&[0, 5]));

        assert_eq!(fields_only(&root), vec!["List[1]".to_string()]);
    }

    #[test]
    fn a_real_git_draws_no_struct_id_finding() {
        // A rule that flagged everything would catch every broken file too.
        for (name, bytes) in [("test.git", TEST_GIT), ("k1_same_git_test.git", SAME_GIT)] {
            let gff = read_gff_from_bytes(bytes).expect("fixture parses");
            let found = findings(&gff.root);
            assert!(found.is_empty(), "{name}: {found:?}");
        }
    }
}
