//! Drawing the two panels and the surface reachable from a collision row.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use eframe::egui;
use egui::RichText;

use rakata_patcher::{Content, Ignored, Kind, Place, Step};

use super::Wanted;

use super::InstallerApp;
use rakata_ui::widgets::{DIRTY, NOTE, PENDING, WRONG};

impl InstallerApp {
    /// The payload, as a tree, with what this makes of each file.
    pub(super) fn source_panel(&mut self, ui: &mut egui::Ui) {
        // Claimed before anything is drawn, and on every path including the
        // ones that return early. A `SidePanel` stores its content's rect as
        // its own state, so content narrower than the panel shrinks it to fit
        // and discards a drag on the frame it happens: the divider then looks
        // locked and the opening width is the minimum rather than the default.
        ui.set_min_width(ui.available_width());
        ui.heading("The mod");
        let Some(payload) = &self.payload else {
            ui.weak(
                "No mod is open. Use `Mod archive...` on the toolbar for a zip, 7z or \
                 rar as it downloaded, or `Mod folder...` for one you unzipped yourself.",
            );
            return;
        };
        ui.monospace(payload.picked.display().to_string());

        if let Some(declined) = payload.declined.clone() {
            ui.separator();
            ui.colored_label(WRONG, declined);
            return;
        }
        ui.weak("Selected files are what will be installed. Correct anything wrong.");

        let mut wanted = None;
        let mut folder_wanted: Option<(Vec<usize>, bool)> = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("All").clicked() {
                wanted = Some(Wanted::Everything);
            }
            if ui.button("None").clicked() {
                wanted = Some(Wanted::Nothing);
            }
            if ui
                .button("What was suggested")
                .on_hover_text("back to the files this would install on its own")
                .clicked()
            {
                wanted = Some(Wanted::WhatWasProposed);
            }
            ui.separator();
            let chosen = payload.chosen.iter().filter(|c| **c).count();
            ui.weak(format!("{chosen} of {} selected", payload.files.len()));
        });
        ui.separator();

        // Grouped by the folder each file sits in, so the mod's own structure
        // is on screen. The right panel has none, and that difference is what
        // says the folders do not survive the install.
        let mut folders: BTreeMap<PathBuf, Vec<usize>> = BTreeMap::new();
        for (at, one) in payload.files.iter().enumerate() {
            let folder = one
                .path
                .parent()
                .and_then(|parent| parent.strip_prefix(payload.unpacked.root()).ok())
                .unwrap_or(Path::new(""))
                .to_path_buf();
            folders.entry(folder).or_default().push(at);
        }

        let mut toggled = None;
        let mut opening = None;
        egui::ScrollArea::vertical()
            .id_salt("source-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (folder, rows) in &folders {
                    let name = if folder.as_os_str().is_empty() {
                        "(the mod's own folder)".to_owned()
                    } else {
                        folder.display().to_string()
                    };
                    egui::CollapsingHeader::new(RichText::new(name).strong())
                        .default_open(true)
                        .id_salt(folder)
                        .show(ui, |ui| {
                            // Per folder, because a mod shipping alternatives
                            // ships one folder per alternative, and taking one
                            // whole is the choice somebody is making.
                            ui.horizontal(|ui| {
                                if ui.small_button("all of this folder").clicked() {
                                    folder_wanted = Some((rows.clone(), true));
                                }
                                if ui.small_button("none").clicked() {
                                    folder_wanted = Some((rows.clone(), false));
                                }
                            });
                            for at in rows {
                                match source_row(ui, payload, *at) {
                                    Clicked::Nothing => {}
                                    Clicked::Box => toggled = Some(*at),
                                    Clicked::Read => {
                                        opening = Some(payload.files[*at].path.clone())
                                    }
                                }
                            }
                        });
                }
            });

        if let Some(path) = opening {
            // Written out first, since an archive's files are index entries
            // until something asks for them.
            match self.realise_one(&path) {
                Ok(()) => self.reading = Some(super::reading::Reading::open(&path)),
                Err(why) => self.trouble = Some(why),
            }
        }
        let changed = toggled.is_some() || wanted.is_some() || folder_wanted.is_some();
        if let Some(payload) = self.payload.as_mut() {
            if let Some(at) = toggled {
                payload.chosen[at] = !payload.chosen[at];
            }
            if let Some(wanted) = wanted {
                payload.choose_all(wanted);
            }
            if let Some((rows, to)) = folder_wanted {
                for at in rows {
                    payload.chosen[at] = to;
                }
            }
        }
        if changed {
            self.replan();
        }
    }

    /// The install as it will be, by the directory each file lands in.
    pub(super) fn destination_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("The installation");
        if self.destinations.is_none() {
            ui.weak("Choose an installation to see what is in it.");
            return;
        }
        self.pre_existing(ui);

        let Some(plan) = &self.plan else {
            ui.separator();
            ui.weak("Nothing selected yet.");
            return;
        };
        self.internal_collisions(ui, plan);

        // Sectioned by directory, so a file going somewhere other than the
        // override is physically elsewhere in the panel rather than an override
        // row with a different label on it.
        let mut sections: BTreeMap<Place, Vec<&Step>> = BTreeMap::new();
        for step in plan.steps() {
            sections.entry(step.place).or_default().push(step);
        }

        egui::ScrollArea::vertical()
            .id_salt("destination-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (place, steps) in sections {
                    ui.separator();
                    ui.label(RichText::new(section_name(place)).strong());
                    for step in steps {
                        self.destination_row(ui, step, place);
                    }
                }
            });
    }

    /// One row: what lands, and what it replaces.
    ///
    /// Nothing in this panel has happened, so what each row would do carries
    /// [`PENDING`]. The name being overwritten carries [`DIRTY`] instead, which
    /// separates the outcome from the file at stake in it: those are the two
    /// things somebody reads a row for and one of them is not recoverable from
    /// the other.
    fn destination_row(&self, ui: &mut egui::Ui, step: &Step, place: Place) {
        ui.horizontal_wrapped(|ui| {
            let landing = name_of(&step.destination);
            match &step.replaces {
                None => {
                    ui.monospace(landing);
                    ui.colored_label(PENDING, "will be added");
                }
                Some(replaced) => {
                    ui.monospace(name_of(&step.source));
                    ui.colored_label(PENDING, "will replace");
                    ui.monospace(RichText::new(name_of(replaced)).color(DIRTY));
                    // The third state, from the record. Only this tool's own
                    // installs are in there, so most rows will not have one.
                    if let Some(who) = self.who_installed(replaced) {
                        ui.weak(format!("installed by {who}"));
                    }
                }
            }
            // Redundant with the section header for all but a handful of rows,
            // and the failure this exists to stop is a file quietly going
            // somewhere nobody expected.
            if place != Place::Override {
                ui.weak(format!("into {}", section_name(place)));
            }
        });
    }

    /// Which of this tool's installs last wrote `path`, if any did.
    fn who_installed(&self, path: &Path) -> Option<&str> {
        let record = self.record.as_ref()?;
        record
            .applied()
            .iter()
            .rev()
            .find(|applied| applied.wrote.iter().any(|wrote| wrote.destination == path))
            .map(|applied| applied.label.as_str())
    }

    /// Collisions already in the override, which this install did not cause.
    fn pre_existing(&mut self, ui: &mut egui::Ui) {
        if self.existing.is_empty() {
            return;
        }
        ui.separator();
        ui.colored_label(
            NOTE,
            format!(
                "{} names in this override are held by more than one file. \
                 They were there before this install and do not block it.",
                self.existing.len()
            ),
        );
        let mut inspecting = None;
        for collision in &self.existing {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(collision.key.to_string());
                let spellings: Vec<String> = collision.paths.iter().map(|p| name_of(p)).collect();
                ui.weak(spellings.join("  and  "));
                match collision.content() {
                    Ok(Content::Same) => ui.weak("identical"),
                    Ok(Content::Different) => ui.colored_label(WRONG, "different files"),
                    Err(_) => ui.weak("could not be compared"),
                };
                if ui.small_button("what holds this?").clicked() {
                    inspecting = Some(collision.clone());
                }
            });
        }
        if inspecting.is_some() {
            self.inspecting = inspecting;
        }
    }

    /// Two selected files landing on one destination, which blocks.
    fn internal_collisions(&self, ui: &mut egui::Ui, plan: &rakata_patcher::Plan) {
        use rakata_patcher::Concern;

        for concern in plan.concerns() {
            let Concern::SameDestination {
                destination,
                sources,
            } = concern
            else {
                continue;
            };
            ui.separator();
            ui.colored_label(
                WRONG,
                format!(
                    "{} files are selected for {}. Choose one.",
                    sources.len(),
                    name_of(destination)
                ),
            );
            for source in sources {
                // Wrapped, because an absolute path is as wide as somebody's
                // directory layout and an unwrapped one holds this panel open
                // against the divider.
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("    {}", source.display())).monospace(),
                    )
                    .wrap(),
                );
            }
        }
    }
}

/// What a row's controls were asked for.
enum Clicked {
    Nothing,
    /// The box, so the selection flips.
    Box,
    /// The file should be opened and read.
    Read,
}

/// One file in the payload, with a box and what it appears to be.
fn source_row(ui: &mut egui::Ui, payload: &super::Payload, at: usize) -> Clicked {
    let one = &payload.files[at];
    let mut clicked = Clicked::Nothing;
    ui.horizontal_wrapped(|ui| {
        let mut chosen = payload.chosen[at];
        if ui.checkbox(&mut chosen, "").changed() {
            clicked = Clicked::Box;
        }
        ui.monospace(name_of(&one.path));
        match one.kind {
            Kind::Resource(_) => {}
            Kind::Ambiguous(_) => {
                ui.colored_label(WRONG, "one of several for this name");
            }
            Kind::Ignored(Ignored::NotAResource) => {
                ui.weak("not something the game loads");
            }
            Kind::Ignored(Ignored::Unpacking) => {
                ui.weak("left by whatever unpacked this");
            }
        }
        // The one file a mod ships to be read by a person is the one that says
        // which of its alternatives to take, and it is otherwise hidden behind
        // being marked as not content.
        if super::reading::is_readable(&one.path) && ui.small_button("read").clicked() {
            clicked = Clicked::Read;
        }
    });
    clicked
}

/// The directory a section stands for.
fn section_name(place: Place) -> &'static str {
    match place {
        Place::Override => "Override",
        Place::Movies => "movies",
        Place::Root => "the installation's own folder",
    }
}

/// A path's last component, which is what a row compares by eye.
fn name_of(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::app::InstallerApp;

    /// The panel claims the width it was given, so the divider can be dragged.
    ///
    /// A `SidePanel` stores its content's rect as its own state. Content
    /// narrower than the panel therefore shrinks it, and a drag is discarded on
    /// the frame it happens: the divider reads as locked and the panel opens at
    /// its minimum rather than its default. Nothing fails when this regresses,
    /// which is why it is pinned here.
    #[test]
    fn the_source_panel_fills_the_width_it_is_given() {
        let ctx = egui::Context::default();
        ctx.set_fonts(egui::FontDefinitions::empty());
        let mut app = InstallerApp::default();
        let asked = 480.0;
        let mut got = 0.0;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(1440.0, 900.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            let response = egui::SidePanel::left("source")
                .resizable(true)
                .min_width(280.0)
                .default_width(asked)
                .show(ctx, |ui| app.source_panel(ui));
            got = response.response.rect.width();
        });

        assert!(
            (got - asked).abs() < 1.0,
            "the panel was asked for {asked} and took {got}, so a drag would be discarded"
        );
    }

    /// Every place has a section name, so a row can never land in an unnamed
    /// one.
    ///
    /// A file going somewhere other than the override is the case this panel
    /// exists to make visible, and an unnamed section would hide it.
    #[test]
    fn every_place_names_its_section() {
        for place in [Place::Override, Place::Movies, Place::Root] {
            assert!(!section_name(place).is_empty(), "{place:?}");
        }
    }
}
