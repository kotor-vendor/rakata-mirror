//! Inventory panel.

use egui::Ui;
use egui_probe::{EguiProbe, Probe};
use rakata_save::{InventoryItemModel, SaveEditorModel};

use super::list_controls;

#[derive(EguiProbe)]
struct InventoryEntryPanel<'a> {
    #[egui_probe(name = "Index")]
    index: &'a mut usize,
    #[egui_probe(name = "Tag")]
    tag: &'a mut String,
    #[egui_probe(name = "Stack")]
    stack_size: &'a mut u16,
    #[egui_probe(name = "Charges")]
    charges: &'a mut u8,
    #[egui_probe(name = "Max Charges")]
    max_charges: &'a mut u8,
    #[egui_probe(name = "New Item")]
    is_new_item: &'a mut bool,
    #[egui_probe(name = "Upgrades")]
    upgrades: &'a mut u32,
}

fn compute_filtered_indices(
    values: &[InventoryItemModel],
    query: &str,
    query_index: Option<usize>,
) -> Vec<usize> {
    values
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            list_controls::contains_ascii_case_insensitive(&entry.tag, query)
                || query_index.is_some_and(|needle| entry.index == needle)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Render inventory summary fields.
pub(super) fn render(ui: &mut Ui, model: &mut SaveEditorModel) -> bool {
    let id = ui.make_persistent_id("inventory-list-controls");
    let mut controls = list_controls::load(ui, id);
    let query = list_controls::normalized_query(controls.query());
    let query_index = query.parse::<usize>().ok();
    let cache_id = id.with("filter-cache");
    let mut filter_cache = list_controls::load_filter_cache(ui, cache_id);
    let total = model.inventory.len();

    let mut page_indices: Vec<usize> = Vec::new();
    if query.is_empty() {
        controls.render_header(ui, total, total);
        let (start, end) = controls.render_pager(ui, total);
        page_indices.extend(start..end);
    } else {
        let filtered_len = filter_cache
            .get_or_update(&query, total, || {
                compute_filtered_indices(&model.inventory, &query, query_index)
            })
            .len();
        controls.render_header(ui, total, filtered_len);
        let (start, end) = controls.render_pager(ui, filtered_len);
        if filtered_len == 0 {
            ui.separator();
            ui.label("No inventory entries match the current search.");
            list_controls::store(ui, id, controls);
            list_controls::store_filter_cache(ui, cache_id, filter_cache);
            return false;
        }
        let filtered = filter_cache.get_or_update(&query, total, || {
            compute_filtered_indices(&model.inventory, &query, query_index)
        });
        page_indices.extend_from_slice(&filtered[start..end]);
    }
    ui.separator();

    let mut any_changed = false;
    for index in page_indices {
        let Some(entry) = model.inventory.get_mut(index) else {
            continue;
        };
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:04}"));
                let mut panel = InventoryEntryPanel {
                    index: &mut entry.index,
                    tag: &mut entry.tag,
                    stack_size: &mut entry.stack_size,
                    charges: &mut entry.charges,
                    max_charges: &mut entry.max_charges,
                    is_new_item: &mut entry.is_new_item,
                    upgrades: &mut entry.upgrades,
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
