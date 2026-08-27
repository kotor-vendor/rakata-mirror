#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

//! Desktop KotOR 1 save editor application entrypoint.
//!
//! This crate is UI-only and consumes `rakata-save` as its backend.

mod app;
mod backup;
mod config;
mod logging;
mod saveflow;
mod session;

/// Launches the native `eframe` application.
fn main() -> eframe::Result<()> {
    let log = logging::start();
    match &log {
        Some(path) => tracing::info!(log = %path.display(), "rakata-saveeditor starting"),
        // Said out loud rather than swallowed. A tool that could not open its
        // own log should report that before it writes to a save, not after.
        None => tracing::warn!("no log file could be opened; this run leaves no record on disk"),
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("rakata-saveeditor")
            .with_min_inner_size([980.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "rakata-saveeditor",
        options,
        Box::new(|_cc| Ok(Box::new(app::SaveEditorApp::restored()))),
    )
}
