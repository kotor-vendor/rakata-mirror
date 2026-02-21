//! Door-state panel.

use egui::Ui;
use egui_probe::{EguiProbe, Probe};
use rakata_save::{DoorModel, SaveEditorModel};

use super::list_controls;

#[derive(EguiProbe)]
struct DoorEntryPanel<'a> {
    #[egui_probe(name = "Module")]
    module_resref: &'a mut String,
    #[egui_probe(name = "Index")]
    index: &'a mut usize,
    #[egui_probe(name = "Tag")]
    tag: &'a mut String,
    #[egui_probe(name = "Locked")]
    locked: &'a mut bool,
    #[egui_probe(name = "Open State")]
    open_state: &'a mut u8,
}

fn compute_filtered_indices(
    values: &[DoorModel],
    query: &str,
    query_index: Option<usize>,
) -> Vec<usize> {
    values
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            list_controls::contains_ascii_case_insensitive(&entry.module_resref, query)
                || list_controls::contains_ascii_case_insensitive(&entry.tag, query)
                || query_index.is_some_and(|needle| entry.index == needle)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Render door-state fields.
pub(super) fn render(ui: &mut Ui, model: &mut SaveEditorModel) -> bool {
    let id = ui.make_persistent_id("doors-list-controls");
    let mut controls = list_controls::load(ui, id);
    let query = list_controls::normalized_query(controls.query());
    let query_index = query.parse::<usize>().ok();
    let cache_id = id.with("filter-cache");
    let mut filter_cache = list_controls::load_filter_cache(ui, cache_id);
    let total = model.doors.len();

    let mut page_indices: Vec<usize> = Vec::new();
    if query.is_empty() {
        controls.render_header(ui, total, total);
        let (start, end) = controls.render_pager(ui, total);
        page_indices.extend(start..end);
    } else {
        let filtered_len = filter_cache
            .get_or_update(&query, total, || {
                compute_filtered_indices(&model.doors, &query, query_index)
            })
            .len();
        controls.render_header(ui, total, filtered_len);
        let (start, end) = controls.render_pager(ui, filtered_len);
        if filtered_len == 0 {
            ui.separator();
            ui.label("No doors match the current search.");
            list_controls::store(ui, id, controls);
            list_controls::store_filter_cache(ui, cache_id, filter_cache);
            return false;
        }
        let filtered = filter_cache.get_or_update(&query, total, || {
            compute_filtered_indices(&model.doors, &query, query_index)
        });
        page_indices.extend_from_slice(&filtered[start..end]);
    }
    ui.separator();

    let mut any_changed = false;
    for index in page_indices {
        let Some(entry) = model.doors.get_mut(index) else {
            continue;
        };
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:03}"));
                let mut panel = DoorEntryPanel {
                    module_resref: &mut entry.module_resref,
                    index: &mut entry.index,
                    tag: &mut entry.tag,
                    locked: &mut entry.locked,
                    open_state: &mut entry.open_state,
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
