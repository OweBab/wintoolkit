use eframe::egui;
use crate::module::{status_bar, ToolModule};

pub struct SyncModule {
    source: String,
    target: String,
    one_way: bool,
    status: String,
}

impl SyncModule {
    pub fn new() -> Self {
        Self { source: String::new(), target: String::new(), one_way: true, status: String::new() }
    }
}

impl ToolModule for SyncModule {
    fn id(&self) -> &'static str { "sync" }
    fn name(&self) -> &'static str { "Folder Sync" }
    fn icon(&self) -> &'static str { "🔁" }
    fn description(&self) -> &'static str { "One-way/two-way sync by size and modified time." }

    fn show(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.horizontal(|ui| { ui.label("Source:"); ui.add(egui::TextEdit::singleline(&mut self.source).desired_width(420.0)); });
            ui.horizontal(|ui| { ui.label("Target:"); ui.add(egui::TextEdit::singleline(&mut self.target).desired_width(420.0)); });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.one_way, true, "One-way (mirror)");
                ui.selectable_value(&mut self.one_way, false, "Two-way");
            });
            ui.horizontal(|ui| {
                if ui.button("Preview").clicked() { self.status = "TODO: build sync plan (copy/update/conflict/delete) without applying.".into(); }
                if ui.button("Sync").clicked() { self.status = "TODO: apply plan on worker thread after confirmation.".into(); }
            });
        });
        if !self.status.is_empty() { ui.label(&self.status); }
        ui.add_space(8.0);
        ui.collapsing("Implementation plan", |ui| {
            ui.label("• Index both sides: relative path -> (size, mtime).");
            ui.label("• One-way: source wins; preview deletions explicitly.");
            ui.label("• Two-way: newer wins; flag conflicts when both changed.");
            ui.label("• Never delete without a preview + explicit confirmation.");
        });
        status_bar(ui, "Planned: preview-then-apply sync with conflict reporting.");
    }
}
