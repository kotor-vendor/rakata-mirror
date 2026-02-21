//! Party-table panel.

use egui::Ui;
use egui_probe::{EguiProbe, Probe};
use rakata_save::{AvailableNpcModel, JournalEntryModel, PartyMemberModel, SaveEditorModel};

use super::list_controls;

#[derive(EguiProbe)]
struct PartySummaryPanel<'a> {
    #[egui_probe(name = "Credits")]
    credits: &'a mut u32,
    #[egui_probe(name = "Party XP")]
    party_xp: &'a mut i32,
    #[egui_probe(name = "Party Cheat Used")]
    cheat_used: &'a mut bool,
}

#[derive(EguiProbe)]
struct PartyMemberEntryPanel<'a> {
    #[egui_probe(name = "Member ID")]
    member_id: &'a mut i32,
    #[egui_probe(name = "Leader")]
    is_leader: &'a mut bool,
}

#[derive(EguiProbe)]
struct AvailableNpcEntryPanel<'a> {
    #[egui_probe(name = "Available")]
    npc_available: &'a mut bool,
    #[egui_probe(name = "Selectable")]
    npc_selectable: &'a mut bool,
}

#[derive(EguiProbe)]
struct JournalEntryPanel<'a> {
    #[egui_probe(name = "Plot ID")]
    plot_id: &'a mut String,
    #[egui_probe(name = "State")]
    state: &'a mut i32,
    #[egui_probe(name = "Date")]
    date: &'a mut u32,
    #[egui_probe(name = "Time")]
    time: &'a mut u32,
}

fn render_party_members(ui: &mut Ui, values: &mut [PartyMemberModel]) -> bool {
    ui.heading("Party Members");
    ui.label(format!("Entries: {}", values.len()));
    if values.is_empty() {
        ui.label("No party members are present in this save.");
        return false;
    }

    let mut any_changed = false;
    for (index, entry) in values.iter_mut().enumerate() {
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:02}"));
                let mut panel = PartyMemberEntryPanel {
                    member_id: &mut entry.member_id,
                    is_leader: &mut entry.is_leader,
                };
                Probe::new(&mut panel).show(ui)
            })
            .inner;
        any_changed |= entry_response.changed();
        ui.separator();
    }

    any_changed
}

fn render_available_npcs(ui: &mut Ui, values: &mut [AvailableNpcModel]) -> bool {
    ui.heading("Available NPCs");
    ui.label(format!("Entries: {}", values.len()));
    if values.is_empty() {
        ui.label("No available NPC rows are present in this save.");
        return false;
    }

    let mut any_changed = false;
    for (index, entry) in values.iter_mut().enumerate() {
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:02}"));
                let mut panel = AvailableNpcEntryPanel {
                    npc_available: &mut entry.npc_available,
                    npc_selectable: &mut entry.npc_selectable,
                };
                Probe::new(&mut panel).show(ui)
            })
            .inner;
        any_changed |= entry_response.changed();
        ui.separator();
    }

    any_changed
}

fn compute_filtered_journal_indices(values: &[JournalEntryModel], query: &str) -> Vec<usize> {
    values
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            list_controls::contains_ascii_case_insensitive(&entry.plot_id, query)
                || entry.state.to_string().contains(query)
                || entry.date.to_string().contains(query)
                || entry.time.to_string().contains(query)
        })
        .map(|(index, _)| index)
        .collect()
}

fn render_journal_entries(ui: &mut Ui, values: &mut [JournalEntryModel]) -> bool {
    ui.heading("Journal Entries");
    ui.label(format!("Entries: {}", values.len()));
    if values.is_empty() {
        ui.label("No journal entries are present in this save.");
        return false;
    }

    let id = ui.make_persistent_id("party-journal-list-controls");
    let mut controls = list_controls::load(ui, id);
    let query = list_controls::normalized_query(controls.query());
    let cache_id = id.with("filter-cache");
    let mut filter_cache = list_controls::load_filter_cache(ui, cache_id);

    let filtered_len = if query.is_empty() {
        values.len()
    } else {
        filter_cache
            .get_or_update(&query, values.len(), || {
                compute_filtered_journal_indices(values, &query)
            })
            .len()
    };

    controls.render_header(ui, values.len(), filtered_len);
    let (start, end) = controls.render_pager(ui, filtered_len);
    ui.separator();

    if filtered_len == 0 {
        ui.label("No journal entries match the current search.");
        list_controls::store(ui, id, controls);
        list_controls::store_filter_cache(ui, cache_id, filter_cache);
        return false;
    }

    let mut page_indices: Vec<usize> = Vec::new();
    if query.is_empty() {
        page_indices.extend(start..end);
    } else {
        let filtered = filter_cache.get_or_update(&query, values.len(), || {
            compute_filtered_journal_indices(values, &query)
        });
        page_indices.extend_from_slice(&filtered[start..end]);
    }

    let mut any_changed = false;
    for index in page_indices {
        let Some(entry) = values.get_mut(index) else {
            continue;
        };
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:03}"));
                let mut panel = JournalEntryPanel {
                    plot_id: &mut entry.plot_id,
                    state: &mut entry.state,
                    date: &mut entry.date,
                    time: &mut entry.time,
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

/// Render party-table fields.
pub(super) fn render(ui: &mut Ui, model: &mut SaveEditorModel) -> bool {
    ui.heading("Summary");
    let mut summary_panel = PartySummaryPanel {
        credits: &mut model.party.credits,
        party_xp: &mut model.party.party_xp,
        cheat_used: &mut model.party.cheat_used,
    };
    let summary_changed = Probe::new(&mut summary_panel).show(ui).changed();

    ui.separator();
    let members_changed = render_party_members(ui, &mut model.party.members);

    ui.separator();
    let available_npcs_changed = render_available_npcs(ui, &mut model.party.available_npcs);

    ui.separator();
    let journal_entries_changed = render_journal_entries(ui, &mut model.party.journal_entries);

    summary_changed || members_changed || available_npcs_changed || journal_entries_changed
}
