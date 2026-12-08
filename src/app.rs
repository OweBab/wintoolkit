use std::time::Instant;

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
    startup: Instant,
    intro_dismissed: bool,
    last_switch: Instant,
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
        let now = Instant::now();
        let mut app = Self {
            modules,
            active: 0,
            startup: now,
            intro_dismissed: false,
            last_switch: now,
        };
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
        self.last_switch = Instant::now();
    }

    fn intro_progress(&self) -> f32 {
        let t = self.startup.elapsed().as_secs_f32();
        // 0..1 over ~1.8s
        (t / 1.8).clamp(0.0, 1.0)
    }

    fn draw_intro(&mut self, ctx: &egui::Context) {
        let p = self.intro_progress();
        if p >= 1.0 {
            self.intro_dismissed = true;
            return;
        }
        ctx.request_repaint();

        if ctx.input(|i| {
            i.pointer.any_click()
                || i.key_pressed(egui::Key::Escape)
                || i.key_pressed(egui::Key::Enter)
                || i.key_pressed(egui::Key::Space)
        }) {
            self.intro_dismissed = true;
            return;
        }

        let fade = if p < 0.15 {
            p / 0.15
        } else if p > 0.82 {
            ((1.0 - p) / 0.18).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let slide = (1.0 - (p / 0.35).clamp(0.0, 1.0)).powf(2.0) * 24.0;
        let accent = egui::Color32::from_rgb(76, 140, 255);

        egui::Area::new(egui::Id::new("intro_overlay"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -10.0 + slide))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(egui::Color32::from_rgba_unmultiplied(
                        24,
                        28,
                        36,
                        (220.0 * fade) as u8,
                    ))
                    .rounding(egui::Rounding::same(18.0))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(76, 140, 255, (140.0 * fade) as u8),
                    ))
                    .inner_margin(egui::Margin::symmetric(36.0, 28.0));
                frame.show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("⚙").size(42.0).color(
                            egui::Color32::from_rgba_unmultiplied(
                                accent.r(),
                                accent.g(),
                                accent.b(),
                                (255.0 * fade) as u8,
                            ),
                        ));
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("WinToolkit").size(34.0).strong().color(
                            egui::Color32::from_rgba_unmultiplied(
                                245,
                                247,
                                250,
                                (255.0 * fade) as u8,
                            ),
                        ));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Fast. Local. No bloat.")
                                .size(14.0)
                                .color(egui::Color32::from_rgba_unmultiplied(
                                    180,
                                    195,
                                    215,
                                    (255.0 * fade) as u8,
                                )),
                        );
                        ui.add_space(14.0);
                        // Simple animated loading bar
                        let bar_w = 220.0;
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(bar_w, 5.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            rect,
                            3.0,
                            egui::Color32::from_rgba_unmultiplied(60, 70, 85, (180.0 * fade) as u8),
                        );
                        let fill = rect.width() * p;
                        let mut fill_rect = rect;
                        fill_rect.set_width(fill);
                        ui.painter().rect_filled(
                            fill_rect,
                            3.0,
                            egui::Color32::from_rgba_unmultiplied(
                                accent.r(),
                                accent.g(),
                                accent.b(),
                                (255.0 * fade) as u8,
                            ),
                        );
                    });
                });
            });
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

        // Animated module transition alpha.
        let switch_t = (self.last_switch.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0);
        let content_alpha = (switch_t * switch_t * (3.0 - 2.0 * switch_t)).clamp(0.0, 1.0); // smoothstep
        if switch_t < 1.0 {
            ctx.request_repaint();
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

            // Fade/slide the module content on switch.
            let offset = (1.0 - content_alpha) * 10.0;
            ui.add_space(0.0);
            let mut child_rect = ui.available_rect_before_wrap();
            child_rect.min.y += offset;
            ui.allocate_ui_at_rect(child_rect, |ui| {
                ui.set_opacity(content_alpha);
                self.modules[active].show(ctx, ui);
            });
        });

        if !self.intro_dismissed {
            self.draw_intro(ctx);
        }
    }
}
