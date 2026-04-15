use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::utw::Utw;

/// Run specific multi-field integrity validation constraints for `.utw` files.
/// Identifies dead map note data and non-unit orientation vectors.
pub fn lint(utw: &Utw) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTW-001: Map note two-gate pattern.
    // If HasMapNote is false, the engine never reads MapNoteEnabled or MapNote.
    if !utw.has_map_note {
        if utw.map_note_enabled {
            diagnostics.push(LintDiagnostic {
                rule_id: "UTW-001",
                fields: vec!["MapNoteEnabled".to_string(), "HasMapNote".to_string()],
                severity: Severity::Warning,
                message: "MapNoteEnabled is set, but HasMapNote is false; this data will be ignored by the engine".into(),
            });
        }

        if utw.map_note.string_ref.is_valid() || !utw.map_note.substrings.is_empty() {
            diagnostics.push(LintDiagnostic {
                rule_id: "UTW-001",
                fields: vec!["MapNote".to_string(), "HasMapNote".to_string()],
                severity: Severity::Warning,
                message: "MapNote is populated, but HasMapNote is false; this data will be ignored by the engine".into(),
            });
        }
    }

    // UTW-002: Orientation normalization.
    // The engine normalizes the orientation vector if it's not exactly 1.0.
    let magnitude_sq = utw.x_orientation * utw.x_orientation
        + utw.y_orientation * utw.y_orientation
        + utw.z_orientation * utw.z_orientation;

    if (magnitude_sq - 1.0).abs() > 0.001 && magnitude_sq > 0.0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTW-002",
            fields: vec![
                "XOrientation".to_string(),
                "YOrientation".to_string(),
                "ZOrientation".to_string(),
            ],
            severity: Severity::Info,
            message: format!(
                "orientation vector magnitude is {:.3}, which is not 1.0; the engine will normalize this at runtime",
                magnitude_sq.sqrt()
            ),
        });
    }

    diagnostics
}
