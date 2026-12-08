use eframe::egui;
use crate::module::{status_bar, ToolModule};
use crate::util::fs::home_dir;

pub struct DiskAnalyzerModule {
    path: String,
    status: String,
}

impl DiskAnalyzerModule {
    pub fn new() -> Self {
        Self {
            path: home_dir().unwrap_or_else(|| "C:\\".into()).to_string_lossy().to_string(),
            status: String::new(),
        }
    }
}

impl ToolModule for DiskAnalyzerModule {
    fn id(&self) -> &'static str { "disk_analyzer" }
    fn name(&self) -> &'static str { "Disk Analyzer" }
    fn icon(&self) -> &'static str { "📊" }
    fn description(&self) -> &'static str { "Scan folder sizes with a visual tree/bar breakdown." }

    fn show(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Path:");
            ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(420.0));
            if ui.button("Scan").clicked() {
                self.status = "TODO: spawn scan worker (walkdir/jwalk) and aggregate sizes.".into();
            }
        });
        if !self.status.is_empty() { ui.label(&self.status); }
        ui.add_space(8.0);
        ui.collapsing("Implementation plan", |ui| {
            ui.label("• Scan on a worker thread; send progress + final tree via mpsc.");
            ui.label("• Tree node: { name, size, children } sorted by size desc.");
            ui.label("• Render as collapsible rows with proportional bars.");
            ui.label("• Drop tree on Clear/deactivate to free memory.");
        });
        status_bar(ui, "Planned: parallel scan + collapsible size bars.");
    }
}
