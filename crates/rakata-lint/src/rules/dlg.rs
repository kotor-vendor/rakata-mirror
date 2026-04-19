use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::dlg::Dlg;

/// Run specific multi-field integrity validation constraints for `.dlg` files.
pub fn lint(dlg: &Dlg) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // DLG-001: Camera Angle Compliance. CameraID is forced to -1 unless CameraAngle is 6.
    let mut camera_compliance = false;
    for node in dlg.entries.iter().chain(dlg.replies.iter()) {
        if node.camera_id != -1 && node.camera_angle != 6 {
            camera_compliance = true;
            break;
        }
    }
    if camera_compliance {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-001",
            fields: vec!["CameraID".to_string(), "CameraAngle".to_string()],
            severity: Severity::Warning,
            message: "CameraID is populated while CameraAngle is not 6; the engine will ignore the CameraID".into(),
        });
    }

    // DLG-002: Conversation Type Mismatch. ComputerType is ignored unless ConversationType is 1.
    if dlg.computer_type != 0 && dlg.conversation_type != 1 {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-002",
            fields: vec!["ComputerType".to_string(), "ConversationType".to_string()],
            severity: Severity::Warning,
            message: "ComputerType is populated but ConversationType is not 1; this is dead data".into(),
        });
    }

    // DLG-003: Ghost Delay Flags. Node delay is 0xFFFFFFFF, sound and vo_resref are blank, and fallback delay is 0.
    let mut ghost_delay = false;
    for node in dlg.entries.iter() {
        if node.delay == u32::MAX && node.sound.is_empty() && node.vo_resref.is_empty() && dlg.delay_entry == 0 {
            ghost_delay = true;
            break;
        }
    }
    for node in dlg.replies.iter() {
        if node.delay == u32::MAX && node.sound.is_empty() && node.vo_resref.is_empty() && dlg.delay_reply == 0 {
            ghost_delay = true;
            break;
        }
    }
    if ghost_delay {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-003",
            fields: vec!["Delay".to_string()],
            severity: Severity::Warning,
            message: "Entry delay is maxed (0xFFFFFFFF) but sound execution fails and parent delay is 0, causing instantaneous termination".into(),
        });
    }

    // DLG-004: Fatal Bounds Checking. Node links pointing out of bounds.
    let entries_len = dlg.entries.len() as u32;
    let replies_len = dlg.replies.len() as u32;
    
    let mut bad_starts = false;
    for link in &dlg.starting_list {
        if link.index >= entries_len {
            bad_starts = true;
            break;
        }
    }
    
    let mut bad_entry_links = false;
    for node in &dlg.entries {
        for link in &node.links {
            if link.index >= replies_len {
                bad_entry_links = true;
                break;
            }
        }
    }
    
    let mut bad_reply_links = false;
    for node in &dlg.replies {
        for link in &node.links {
            if link.index >= entries_len {
                bad_reply_links = true;
                break;
            }
        }
    }
    
    if bad_starts || bad_entry_links || bad_reply_links {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-004",
            fields: vec!["Index".to_string()],
            severity: Severity::Error,
            message: "Node link index exceeds array bounds, which will trigger a fatal engine load failure".into(),
        });
    }

    // DLG-005: Context Zeroing. FadeType is 0, but FadeDelay, FadeLength or FadeColor are set.
    let mut context_zeroing = false;
    for node in dlg.entries.iter().chain(dlg.replies.iter()) {
        if node.fade_type == 0 {
            if node.fade_delay > 0.0 || node.fade_length > 0.0 || node.fade_color != [0.0, 0.0, 0.0] {
                context_zeroing = true;
                break;
            }
        }
    }
    if context_zeroing {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-005",
            fields: vec!["FadeDelay".to_string(), "FadeLength".to_string(), "FadeColor".to_string()],
            severity: Severity::Warning,
            message: "Fade delay/length/color is configured but FadeType is 0, causing the engine to discard the timings".into(),
        });
    }

    diagnostics
}
