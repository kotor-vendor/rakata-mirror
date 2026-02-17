//! Validation diagnostics panel.

use std::collections::BTreeMap;

use egui::{Color32, RichText, Ui};
use rakata_save::{SaveValidationDiagnostic, SaveValidationReport, SaveValidationSeverity};

/// Render validation controls/diagnostics.
///
/// Returns `true` when user requested a validation run.
pub(super) fn render(
    ui: &mut Ui,
    report: Option<&SaveValidationReport>,
    validate_before_save: &mut bool,
) -> bool {
    let mut run_requested = false;

    ui.horizontal(|ui| {
        ui.checkbox(validate_before_save, "Validate before save");
        if ui.button("Run Validation Now").clicked() {
            run_requested = true;
        }
    });
    ui.separator();

    let Some(report) = report else {
        ui.label("No validation report yet. Run validation to inspect diagnostics.");
        return run_requested;
    };

    let error_count = report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == SaveValidationSeverity::Error)
        .count();
    let warning_count = report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == SaveValidationSeverity::Warning)
        .count();
    ui.horizontal(|ui| {
        ui.label(format!("Diagnostics: {}", report.diagnostics.len()));
        ui.label(RichText::new(format!("Errors: {error_count}")).color(Color32::RED));
        ui.label(RichText::new(format!("Warnings: {warning_count}")).color(Color32::YELLOW));
    });
    ui.separator();

    if report.diagnostics.is_empty() {
        ui.label("No diagnostics. Save model is clean.");
        return run_requested;
    }

    let grouped = group_diagnostics_by_scope(&report.diagnostics);
    for (scope, diagnostics) in grouped {
        let error_count = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == SaveValidationSeverity::Error)
            .count();
        let warning_count = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == SaveValidationSeverity::Warning)
            .count();
        let title = format!(
            "{} ({} total, {} errors, {} warnings)",
            scope,
            diagnostics.len(),
            error_count,
            warning_count
        );
        ui.collapsing(title, |ui| {
            for diagnostic in diagnostics {
                let (label, color) = match diagnostic.severity {
                    SaveValidationSeverity::Error => ("Error", Color32::RED),
                    SaveValidationSeverity::Warning => ("Warning", Color32::YELLOW),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(label).color(color).strong());
                    ui.monospace(diagnostic.code);
                    ui.monospace(diagnostic.path.as_str());
                });
                ui.label(diagnostic.message.as_str());
                ui.separator();
            }
        });
    }

    run_requested
}

fn group_diagnostics_by_scope(
    diagnostics: &[SaveValidationDiagnostic],
) -> BTreeMap<String, Vec<&SaveValidationDiagnostic>> {
    let mut grouped: BTreeMap<String, Vec<&SaveValidationDiagnostic>> = BTreeMap::new();
    for diagnostic in diagnostics {
        let scope = scope_from_path(&diagnostic.path).to_string();
        grouped.entry(scope).or_default().push(diagnostic);
    }
    grouped
}

fn scope_from_path(path: &str) -> &str {
    path.split(['.', '[']).next().unwrap_or(path)
}
