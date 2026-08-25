use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use rakata_formats::{GffStruct, GffValue};
use rakata_generics::Ifo;

/// The struct id every element of the module IFO's own `Creature List` must
/// carry.
///
/// The same constant, and the same silent skip, that GIT's area
/// `Creature List` uses. Two containers, one label, one gate.
const LIMBO_CREATURE_ID: i32 = 4;

/// Phase 1 lint rules for `.ifo` (module info) files.
///
/// Takes the raw `root` alongside the typed view for the same reason the GIT
/// rules do: `IFO-007` checks element struct ids, and a struct id belongs to
/// the element record rather than being a value inside the struct, so
/// `Ifo::from_gff` has nowhere to keep it.
pub fn lint(ifo: &Ifo, root: &GffStruct) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // IFO-001: Direction Fallback
    if ifo.entry_dir_x == 0.0 && ifo.entry_dir_y == 0.0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-001",
            fields: vec![path("Mod_Entry_Dir_X"), path("Mod_Entry_Dir_Y")],
            severity: Severity::Warning,
            message: "Entry direction evaluates to 0.0; the engine will lock the player spawn facing east (1.0, 0.0)".into(),
        });
    }

    // IFO-002: Mod_XPScale is inert. Zero stays the trigger because it is what
    // somebody sets when trying to disable XP, which is the author who needs
    // telling that the edit does nothing.
    if ifo.xp_scale == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-002",
            fields: vec![path("Mod_XPScale")],
            severity: Severity::Info,
            message: "Mod_XPScale is 0, but the engine strictly ignores this and never applies it to awarded XP, so setting it has no in-engine effect".into(),
        });
    }

    // IFO-003: Eternal Day/Night Bounds
    if ifo.dawn_hour == ifo.dusk_hour {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-003",
            fields: vec![path("Mod_DawnHour"), path("Mod_DuskHour")],
            severity: Severity::Warning,
            message: "Dawn and Dusk hours are identical; the engine forcibly overrides transition indices to 3/4 to avoid lighting loop crashes.".into(),
        });
    }

    // IFO-004: Void Area Initialization
    if ifo.areas.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-004",
            fields: vec![path("Mod_Area_list")],
            severity: Severity::Error,
            message: "Area list is completely empty, which will fault the engine load cycle".into(),
        });
    }

    // IFO-005: Dangling NWM Structure
    if ifo.is_nwm_file && ifo.nwm_res_name.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-005",
            fields: vec![path("Mod_IsNWMFile"), path("Mod_NWMResName")],
            severity: Severity::Warning,
            message: "Module flagged as NWM file but no NWM resource name is provided, leading to unstable execution".into(),
        });
    }

    diagnostics.extend(limbo_creature_struct_ids(root));

    diagnostics
}

/// **IFO-007 (Limbo Creature Struct Id):** errors when an element of the
/// module IFO's own `Creature List` does not carry struct id `4`.
///
/// A module IFO holds the party members who are not in the active area, each
/// an object id plus a full creature blob, under a `Creature List` it takes
/// bare with no `Mod_` prefix. Reading it is gated on the element's struct id
/// against the same constant GIT's area creatures use, and a mismatch skips
/// the element without a word, so a party member disappears from a save with
/// nothing recording that anyone went missing.
///
/// **The read is not save-conditional**, even though the list only turns up in
/// saves in practice. It sits outside the block guarding `Mod_PlayerList` and
/// runs on every module load, so this applies to any IFO carrying the list
/// rather than to saves, and the message says nothing about saves.
///
/// Documented on `docs/src/formats/gff/ifo.md` under limbo creatures.
fn limbo_creature_struct_ids(root: &GffStruct) -> Vec<LintDiagnostic> {
    let Some(GffValue::List(creatures)) = root.field("Creature List") else {
        return Vec::new();
    };
    creatures
        .iter()
        .enumerate()
        .filter(|(_, creature)| creature.struct_id != LIMBO_CREATURE_ID)
        .map(|(index, creature)| LintDiagnostic {
            rule_id: "IFO-007",
            fields: vec![at("Creature List[]", &[index])],
            severity: Severity::Error,
            message: format!(
                "element carries struct id {}, but the engine tests every entry of this list against {LIMBO_CREATURE_ID} and skips any that differs, so this party member is silently dropped",
                creature.struct_id
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff_label;

    use rakata_formats::Gff;

    /// `Ifo::default()` trips several other rules, so pick IFO-002 out by id
    /// rather than asserting on the diagnostic count.
    fn ifo_002(diags: &[LintDiagnostic]) -> Option<&LintDiagnostic> {
        diags.iter().find(|d| d.rule_id == "IFO-002")
    }

    #[test]
    fn zero_xp_scale_reports_the_field_as_inert() {
        let ifo = Ifo {
            xp_scale: 0,
            ..Ifo::default()
        };
        let diags = lint(&ifo, &GffStruct::new(-1));
        let d = ifo_002(&diags).expect("IFO-002 must fire on a zero scale");

        // Info, not Warning: the engine never applies this field, so a zero
        // has no consequence to warn about.
        assert_eq!(d.severity, Severity::Info);
        assert_eq!(
            d.fields.iter().map(ToString::to_string).collect::<Vec<_>>(),
            vec!["Mod_XPScale".to_string()]
        );

        // The message must not promise a gameplay effect. It said XP would
        // halt, which does not happen, and that is what this rule exists to
        // stop telling people.
        assert!(d.message.contains("no in-engine effect"));
        assert!(!d.message.to_lowercase().contains("halt"));
    }

    #[test]
    fn non_zero_xp_scale_is_silent() {
        let ifo = Ifo {
            xp_scale: 10,
            ..Ifo::default()
        };
        assert!(ifo_002(&lint(&ifo, &GffStruct::new(-1))).is_none());
    }

    /// A root carrying a `Creature List` whose elements have these struct ids.
    fn root_with_limbo(struct_ids: &[i32]) -> GffStruct {
        let mut root = GffStruct::new(-1);
        root.push_field(
            gff_label!("Creature List"),
            GffValue::List(struct_ids.iter().map(|id| GffStruct::new(*id)).collect()),
        );
        root
    }

    fn limbo_fields(root: &GffStruct) -> Vec<String> {
        limbo_creature_struct_ids(root)
            .into_iter()
            .flat_map(|d| d.fields)
            .map(|path| path.to_string())
            .collect()
    }

    #[test]
    fn a_limbo_creature_on_the_wrong_struct_id_is_reported() {
        let root = root_with_limbo(&[4, 9, 4]);

        let found = limbo_creature_struct_ids(&root);
        assert_eq!(found.len(), 1, "{:?}", limbo_fields(&root));
        assert_eq!(found[0].rule_id, "IFO-007");
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(
            found[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Creature List[1]".to_string()]
        );
        // The read runs on every module load rather than under the save gate,
        // so the message must not tell an author this is about saves.
        assert!(
            !found[0].message.to_lowercase().contains("save"),
            "{}",
            found[0].message
        );
    }

    #[test]
    fn the_right_struct_id_and_an_absent_list_are_both_silent() {
        assert!(limbo_creature_struct_ids(&root_with_limbo(&[4, 4])).is_empty());
        assert!(limbo_creature_struct_ids(&GffStruct::new(-1)).is_empty());
    }

    #[test]
    fn the_schema_recognises_the_label_this_rule_checks() {
        // The two would otherwise contradict each other: without the schema
        // entry, SCHEMA-003 reports `Creature List` as a field the engine does
        // not know while IFO-007 checks struct ids on it. Every save's module
        // IFO drew that spurious diagnostic.
        let gff = Gff::new(*b"IFO ", root_with_limbo(&[9]));
        let diagnostics = crate::lint(&gff);

        let unrecognized: Vec<&LintDiagnostic> = diagnostics
            .iter()
            .filter(|d| {
                d.rule_id == "SCHEMA-003"
                    && d.fields.iter().any(|f| f.to_string() == "Creature List")
            })
            .collect();
        assert!(
            unrecognized.is_empty(),
            "the schema must declare the label: {unrecognized:?}"
        );
        assert!(
            diagnostics.iter().any(|d| d.rule_id == "IFO-007"),
            "and the rule must still reach it: {diagnostics:?}"
        );
    }
}
