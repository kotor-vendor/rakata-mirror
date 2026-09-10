#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

//! Installing loose-file mods where the filesystem distinguishes case.
//!
//! UI only. Everything about what an install would do lives in
//! `rakata-patcher`, and this decides what to show and when to ask.

mod app;
mod installflow;
mod settings;

/// Launches the native application.
fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    // Said at startup so a run that did nothing is distinguishable from one
    // that could not start. Where the records go is the part worth naming:
    // without it, an install nobody can undo looks the same as one nobody made.
    match settings::state_directory() {
        Some(dir) => tracing::info!(records = %dir.join("records").display(), "starting"),
        None => tracing::warn!(
            "this platform names no state directory, so nothing will be recorded and \
             no install made in this session can be taken back"
        ),
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("rakata-modinstaller")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1020.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "rakata-modinstaller",
        options,
        Box::new(|cc| {
            // What lets a screenshot be drawn from its path. Installed once,
            // because the loaders hold the decoded texture cache.
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(app::InstallerApp::restored()))
        }),
    )
}
