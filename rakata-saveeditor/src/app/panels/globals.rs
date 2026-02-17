//! Globals panel.

use egui::Ui;
use egui_probe::{EguiProbe, Probe};
use rakata_save::{BooleanGlobalModel, NumberGlobalModel, SaveEditorModel};

use super::list_controls;

#[derive(EguiProbe)]
struct NumberGlobalEntryPanel<'a> {
    #[egui_probe(name = "Name")]
    name: &'a mut String,
    #[egui_probe(name = "Value")]
    value: &'a mut u8,
}

#[derive(EguiProbe)]
struct BooleanGlobalEntryPanel<'a> {
    #[egui_probe(name = "Name")]
    name: &'a mut String,
    #[egui_probe(name = "Value")]
    value: &'a mut bool,
}

fn compute_filtered_indices_number(values: &[NumberGlobalModel], query: &str) -> Vec<usize> {
    values
        .iter()
        .enumerate()
        .filter(|(_, entry)| list_controls::contains_ascii_case_insensitive(&entry.name, query))
        .map(|(index, _)| index)
        .collect()
}

fn compute_filtered_indices_boolean(values: &[BooleanGlobalModel], query: &str) -> Vec<usize> {
    values
        .iter()
        .enumerate()
        .filter(|(_, entry)| list_controls::contains_ascii_case_insensitive(&entry.name, query))
        .map(|(index, _)| index)
        .collect()
}

fn render_number_globals(ui: &mut Ui, values: &mut [NumberGlobalModel]) -> bool {
    let id = ui.make_persistent_id("globals-number-list-controls");
    let mut controls = list_controls::load(ui, id);
    let query = list_controls::normalized_query(controls.query());
    let cache_id = id.with("filter-cache");
    let mut filter_cache = list_controls::load_filter_cache(ui, cache_id);
    let total = values.len();

    let mut page_indices: Vec<usize> = Vec::new();
    if query.is_empty() {
        controls.render_header(ui, total, total);
        let (start, end) = controls.render_pager(ui, total);
        page_indices.extend(start..end);
    } else {
        let filtered_len = filter_cache
            .get_or_update(&query, total, || {
                compute_filtered_indices_number(values, &query)
            })
            .len();
        controls.render_header(ui, total, filtered_len);
        let (start, end) = controls.render_pager(ui, filtered_len);
        if filtered_len == 0 {
            ui.separator();
            ui.label("No number globals match the current search.");
            list_controls::store(ui, id, controls);
            list_controls::store_filter_cache(ui, cache_id, filter_cache);
            return false;
        }
        let filtered = filter_cache.get_or_update(&query, total, || {
            compute_filtered_indices_number(values, &query)
        });
        page_indices.extend_from_slice(&filtered[start..end]);
    }
    ui.separator();

    let mut any_changed = false;
    for index in page_indices {
        let Some(entry) = values.get_mut(index) else {
            continue;
        };
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:04}"));
                let mut panel = NumberGlobalEntryPanel {
                    name: &mut entry.name,
                    value: &mut entry.value,
                };
                Probe::new(&mut panel).show(ui)
            })
            .inner;
        any_changed |= entry_response.changed();
        ui.separator();
    }

    if any_changed && !query.is_empty() {
        filter_cache.mark_dirty();
    }

    list_controls::store(ui, id, controls);
    list_controls::store_filter_cache(ui, cache_id, filter_cache);
    any_changed
}

fn render_boolean_globals(ui: &mut Ui, values: &mut [BooleanGlobalModel]) -> bool {
    let id = ui.make_persistent_id("globals-boolean-list-controls");
    let mut controls = list_controls::load(ui, id);
    let query = list_controls::normalized_query(controls.query());
    let cache_id = id.with("filter-cache");
    let mut filter_cache = list_controls::load_filter_cache(ui, cache_id);
    let total = values.len();

    let mut page_indices: Vec<usize> = Vec::new();
    if query.is_empty() {
        controls.render_header(ui, total, total);
        let (start, end) = controls.render_pager(ui, total);
        page_indices.extend(start..end);
    } else {
        let filtered_len = filter_cache
            .get_or_update(&query, total, || {
                compute_filtered_indices_boolean(values, &query)
            })
            .len();
        controls.render_header(ui, total, filtered_len);
        let (start, end) = controls.render_pager(ui, filtered_len);
        if filtered_len == 0 {
            ui.separator();
            ui.label("No boolean globals match the current search.");
            list_controls::store(ui, id, controls);
            list_controls::store_filter_cache(ui, cache_id, filter_cache);
            return false;
        }
        let filtered = filter_cache.get_or_update(&query, total, || {
            compute_filtered_indices_boolean(values, &query)
        });
        page_indices.extend_from_slice(&filtered[start..end]);
    }
    ui.separator();

    let mut any_changed = false;
    for index in page_indices {
        let Some(entry) = values.get_mut(index) else {
            continue;
        };
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:04}"));
                let mut panel = BooleanGlobalEntryPanel {
                    name: &mut entry.name,
                    value: &mut entry.value,
                };
                Probe::new(&mut panel).show(ui)
            })
            .inner;
        any_changed |= entry_response.changed();
        ui.separator();
    }

    if any_changed && !query.is_empty() {
        filter_cache.mark_dirty();
    }

    list_controls::store(ui, id, controls);
    list_controls::store_filter_cache(ui, cache_id, filter_cache);
    any_changed
}

/// Render global variable editors.
pub(super) fn render(ui: &mut Ui, model: &mut SaveEditorModel) -> bool {
    ui.heading("Number Globals");
    let number_changed = render_number_globals(ui, &mut model.globals.numbers);

    ui.separator();
    ui.heading("Boolean Globals");
    let boolean_changed = render_boolean_globals(ui, &mut model.globals.booleans);

    number_changed || boolean_changed
}
