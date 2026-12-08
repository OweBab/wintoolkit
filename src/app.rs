use eframe::egui;

use crate::module::ToolModule;
use crate::modules::{
    archive::ArchiveModule, diff::DiffModule, disk_analyzer::DiskAnalyzerModule,
    file_manager::FileManagerModule, quick_utils::QuickUtilsModule, search::SearchModule,
    sync::SyncModule,
};

pub struct WinToolkitApp {
    modules: Vec<Box<dyn ToolModule>>,
    active: usize,
}

impl WinToolkitApp {
    pub fn new() -> Self {
        let modules: Vec<Box<dyn ToolModule>> = vec![
            Box::new(FileManagerModule::new()),  // 1
            Box::new(SearchModule::new()),       // 3 (placed early for convenience)
            Box::new(ArchiveModule::new()),      // 2
            Box::new(QuickUtilsModule::new()),   // 4
            Box::new(DiskAnalyzerModule::new()), // 5
            Box::new(SyncModule::new()),         // 6
            Box::new(DiffModule::new()),         // 7
        ];
        let mut app = Self { modules, active: 0 };
        app.modules[0].on_activate();
        app
    }

    fn set_active(&mut self, index: usize) {
        if index == self.active || index >= self.modules.len() {
            return;
        }
        self.modules[self.active].on_deactivate();
        self.active = index;
        self.modules[self.active].on_activate();
    }
}

impl eframe::App for WinToolkitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Background-only tick for modules that need it (e.g. hotkey daemon).
        for (i, module) in self.modules.iter_mut().enumerate() {
            if i != self.active && module.is_background() {
                module.background_tick(ctx);
            }
        }

        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(230.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("⚙").size(22.0));
                    ui.vertical(|ui| {
                        ui.heading(egui::RichText::new("WinToolkit").size(22.0).strong());
                        ui.label(
                            egui::RichText::new("Fast, local, no bloat")
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                    });
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("TOOLS")
                        .small()
                        .strong()
                        .color(ui.visuals().weak_text_color()),
                );
                ui.add_space(6.0);

                for i in 0..self.modules.len() {
                    let selected = i == self.active;
                    let label = format!("{}  {}", self.modules[i].icon(), self.modules[i].name());
                    let button = egui::Button::new(egui::RichText::new(label).size(14.5))
                        .fill(if selected {
                            ui.visuals().selection.bg_fill.linear_multiply(0.35)
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if selected {
                            egui::Stroke::new(1.0_f32, ui.visuals().selection.bg_fill)
                        } else {
                            egui::Stroke::NONE
                        });
                    let resp = ui.add_sized([ui.available_width(), 36.0], button);
                    if resp.clicked() {
                        self.set_active(i);
                    }
                    resp.on_hover_text(self.modules[i].description());
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new("MIT License • no telemetry")
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.label(
                        egui::RichText::new("v0.1.0")
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Active: {}",
                            self.modules[self.active].name()
                        ))
                        .small(),
                    );
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let active = self.active;

            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(4.0, 2.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} {}",
                                self.modules[active].icon(),
                                self.modules[active].name()
                            ))
                            .size(24.0)
                            .strong(),
                        );
                    });
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(self.modules[active].description())
                            .color(ui.visuals().weak_text_color()),
                    );
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            self.modules[active].show(ctx, ui);
        });
    }
}
