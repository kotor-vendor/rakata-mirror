//! Shared search + pagination controls for large editable lists.

use egui::{Id, Ui};
#[cfg(feature = "tracing")]
use std::time::Instant;

/// Stateful controls for filtering and paging a long list.
#[derive(Debug, Clone)]
pub(super) struct ListControls {
    query: String,
    page: usize,
    page_size: usize,
}

impl Default for ListControls {
    fn default() -> Self {
        Self {
            query: String::new(),
            page: 0,
            page_size: 25,
        }
    }
}

impl ListControls {
    /// Active search query.
    pub(super) fn query(&self) -> &str {
        &self.query
    }

    /// Render controls and return whether query/page parameters changed.
    pub(super) fn render_header(&mut self, ui: &mut Ui, total: usize, filtered: usize) -> bool {
        let mut changed = false;

        ui.horizontal(|ui| {
            ui.label("Search");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut self.query).hint_text("contains..."))
                .changed();

            ui.separator();
            ui.label("Page Size");

            for size in [25_usize, 50, 100, 200] {
                if ui
                    .selectable_value(&mut self.page_size, size, size.to_string())
                    .changed()
                {
                    changed = true;
                    self.page = 0;
                }
            }

            ui.separator();
            if self.query.trim().is_empty() {
                ui.label(format!("Entries: {total}"));
            } else {
                ui.label(format!("Showing {filtered}/{total}"));
            }
        });

        changed
    }

    /// Render pager controls and clamp page index.
    pub(super) fn render_pager(&mut self, ui: &mut Ui, filtered: usize) -> (usize, usize) {
        let total_pages = if filtered == 0 {
            1
        } else {
            filtered.div_ceil(self.page_size)
        };
        if self.page >= total_pages {
            self.page = total_pages.saturating_sub(1);
        }

        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.page > 0, egui::Button::new("Prev"))
                .clicked()
            {
                self.page = self.page.saturating_sub(1);
            }
            ui.label(format!("Page {}/{}", self.page + 1, total_pages));
            if ui
                .add_enabled(self.page + 1 < total_pages, egui::Button::new("Next"))
                .clicked()
            {
                self.page += 1;
            }
        });

        let start = self.page * self.page_size;
        let end = (start + self.page_size).min(filtered);
        (start, end)
    }
}

/// Load controls from egui temporary UI state.
pub(super) fn load(ui: &Ui, id: Id) -> ListControls {
    ui.ctx()
        .data_mut(|data| data.get_temp::<ListControls>(id).unwrap_or_default())
}

/// Store controls to egui temporary UI state.
pub(super) fn store(ui: &Ui, id: Id, controls: ListControls) {
    ui.ctx().data_mut(|data| data.insert_temp(id, controls));
}

/// Cached filtered indices for large list panels.
#[derive(Debug, Clone, Default)]
pub(super) struct FilterCache {
    query: String,
    source_len: usize,
    indices: Vec<usize>,
    dirty: bool,
}

impl FilterCache {
    /// Mark cache stale after list edits that affect filter membership.
    pub(super) fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Return cached filtered indices, recomputing only when required.
    pub(super) fn get_or_update<F>(&mut self, query: &str, source_len: usize, build: F) -> &[usize]
    where
        F: FnOnce() -> Vec<usize>,
    {
        if self.dirty || self.query != query || self.source_len != source_len {
            #[cfg(feature = "tracing")]
            let started = Instant::now();

            self.indices = build();
            self.query.clear();
            self.query.push_str(query);
            self.source_len = source_len;
            self.dirty = false;

            #[cfg(feature = "tracing")]
            crate::trace_debug!(
                query = query,
                source_len = source_len,
                filtered_len = self.indices.len(),
                elapsed_ms = started.elapsed().as_secs_f64() * 1000.0,
                "recomputed list filter cache"
            );
        }
        &self.indices
    }
}

/// Load filter cache from egui temporary UI state.
pub(super) fn load_filter_cache(ui: &Ui, id: Id) -> FilterCache {
    ui.ctx()
        .data_mut(|data| data.get_temp::<FilterCache>(id).unwrap_or_default())
}

/// Store filter cache to egui temporary UI state.
pub(super) fn store_filter_cache(ui: &Ui, id: Id, cache: FilterCache) {
    ui.ctx().data_mut(|data| data.insert_temp(id, cache));
}

/// Normalize a search query for case-insensitive ASCII matching.
pub(super) fn normalized_query(query: &str) -> String {
    query.trim().to_ascii_lowercase()
}

/// Return whether `value` contains `query` using ASCII case-insensitive
/// matching without allocating a lowercased copy of `value`.
pub(super) fn contains_ascii_case_insensitive(value: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    if query.len() > value.len() {
        return false;
    }

    let needle = query.as_bytes();
    value
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}
