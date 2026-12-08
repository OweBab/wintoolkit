use eframe::egui;
use crate::module::{status_bar, ToolModule};

pub struct DiffModule {
    left_path: String,
    right_path: String,
    left_text: String,
    right_text: String,
    status: String,
}

impl DiffModule {
    pub fn new() -> Self {
        Self {
            left_path: String::new(),
            right_path: String::new(),
            left_text: String::new(),
            right_text: String::new(),
            status: String::new(),
        }
    }
}

impl ToolModule for DiffModule {
    fn id(&self) -> &'static str { "diff" }
    fn name(&self) -> &'static str { "Diff" }
    fn icon(&self) -> &'static str { "📝" }
    fn description(&self) -> &'static str { "Side-by-side text comparison and basic directory diff." }

    fn show(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Left:");
            ui.add(egui::TextEdit::singleline(&mut self.left_path).desired_width(260.0));
            ui.label("Right:");
            ui.add(egui::TextEdit::singleline(&mut self.right_path).desired_width(260.0));
            if ui.button("Load & Diff").clicked() {
                // Minimal, real file loading for the starter.
                let l = std::fs::read_to_string(&self.left_path);
                let r = std::fs::read_to_string(&self.right_path);
                match (l, r) {
                    (Ok(lt), Ok(rt)) => { self.left_text = lt; self.right_text = rt; self.status = "Loaded. TODO: compute/render line diff with `similar` crate.".into(); }
                    (Err(e), _) => self.status = format!("Left load failed: {e}"),
                    (_, Err(e)) => self.status = format!("Right load failed: {e}"),
                }
            }
        });
        if !self.status.is_empty() { ui.label(&self.status); }
        ui.add_space(4.0);

        ui.columns(2, |cols| {
            cols[0].label(egui::RichText::new("Left").strong());
            egui::ScrollArea::vertical().id_source("diff_left").show(&mut cols[0], |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.left_text).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
            });
            cols[1].label(egui::RichText::new("Right").strong());
            egui::ScrollArea::vertical().id_source("diff_right").show(&mut cols[1], |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.right_text).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
            });
        });

        ui.add_space(6.0);
        ui.collapsing("Implementation plan", |ui| {
            ui.label("• Text diff: `similar` crate (Myers) -> line ops (equal/insert/delete).");
            ui.label("• Render colored line backgrounds (green/red/gray) in read-only viewers.");
            ui.label("• Directory diff: compare relative paths + size/mtime, optional content hash.");
            ui.label("• Drop loaded buffers on deactivate for large files.");
        });
        status_bar(ui, "Planned: line diff via `similar`, directory diff by metadata/hash.");
    }
}
