use eframe::egui;
use crate::module::{status_bar, ToolModule};

#[derive(Default)]
pub struct ArchiveModule {
    archive_path: String,
    output_dir: String,
    status: String,
}

impl ArchiveModule {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ToolModule for ArchiveModule {
    fn id(&self) -> &'static str { "archive" }
    fn name(&self) -> &'static str { "Archive Manager" }
    fn icon(&self) -> &'static str { "🗜" }
    fn description(&self) -> &'static str { "Compress and extract .zip and .7z archives." }

    fn show(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.label("Extract or create archives. (Placeholder UI — backend next.)");
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Extract").strong());
            ui.horizontal(|ui| {
                ui.label("Archive:");
                ui.add(egui::TextEdit::singleline(&mut self.archive_path).desired_width(420.0).hint_text("C:\\path\\file.zip"));
            });
            ui.horizontal(|ui| {
                ui.label("Output: ");
                ui.add(egui::TextEdit::singleline(&mut self.output_dir).desired_width(420.0).hint_text("C:\\path\\output"));
            });
            ui.horizontal(|ui| {
                if ui.button("Extract").clicked() {
                    self.status = "TODO: run extraction on worker thread (zip/sevenz-rust).".into();
                }
                if ui.button("Compress folder...").clicked() {
                    self.status = "TODO: walk folder and write archive on worker thread.".into();
                }
            });
        });
        if !self.status.is_empty() { ui.add_space(6.0); ui.label(&self.status); }

        ui.add_space(10.0);
        ui.collapsing("Implementation plan", |ui| {
            ui.label("• .zip: `zip` crate (pure Rust).");
            ui.label("• .7z: `sevenz-rust` crate.");
            ui.label("• Worker thread + mpsc progress (current file, bytes).");
            ui.label("• No in-memory archive buffers when inactive.");
        });
        status_bar(ui, "Planned formats: .zip, .7z");
    }
}
