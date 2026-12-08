use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui;

use crate::module::{status_bar, ToolModule};
use crate::util::fs::{display_name, format_size, home_dir};

#[derive(Clone, Debug)]
struct FsEntry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
    modified: String,
}

struct Pane {
    path: PathBuf,
    edit_path: String,
    entries: Vec<FsEntry>,
    selected: Option<usize>,
    error: Option<String>,
}

impl Pane {
    fn new(path: PathBuf) -> Self {
        let mut pane = Self {
            edit_path: path.to_string_lossy().to_string(),
            path,
            entries: Vec::new(),
            selected: None,
            error: None,
        };
        pane.refresh();
        pane
    }

    fn refresh(&mut self) {
        self.selected = None;
        self.error = None;
        self.edit_path = self.path.to_string_lossy().to_string();
        match read_dir_entries(&self.path) {
            Ok(entries) => self.entries = entries,
            Err(e) => {
                self.entries.clear();
                self.error = Some(e);
            }
        }
    }

    fn navigate(&mut self, path: PathBuf) {
        self.path = path;
        self.refresh();
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.path.parent().map(|p| p.to_path_buf()) {
            self.navigate(parent);
        }
    }

    fn selected_entry(&self) -> Option<&FsEntry> {
        self.selected.and_then(|i| self.entries.get(i))
    }
}

#[derive(Default)]
enum PaneEvent {
    #[default]
    None,
    GoUp,
    Refresh,
    Navigate(PathBuf),
    Select(usize),
    Open(PathBuf),
    PathSubmitted(PathBuf),
}

#[derive(Default)]
struct PendingAction {
    rename: Option<String>,
    new_folder: Option<String>,
    confirm_delete: bool,
    message: Option<String>,
}

pub struct FileManagerModule {
    left: Pane,
    right: Pane,
    active_pane: usize, // 0 = left, 1 = right
    pending: PendingAction,
    initialized: bool,
}

impl FileManagerModule {
    pub fn new() -> Self {
        let left_path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("C:\\"));
        let right_path = home_dir().unwrap_or_else(|| PathBuf::from("C:\\"));
        Self {
            left: Pane::new(left_path),
            right: Pane::new(right_path),
            active_pane: 0,
            pending: PendingAction::default(),
            initialized: false,
        }
    }

    fn active_pane_mut(&mut self) -> &mut Pane {
        if self.active_pane == 0 {
            &mut self.left
        } else {
            &mut self.right
        }
    }

    fn active_pane_ref(&self) -> &Pane {
        if self.active_pane == 0 {
            &self.left
        } else {
            &self.right
        }
    }

    fn active_and_inactive(&mut self) -> (&mut Pane, &mut Pane) {
        if self.active_pane == 0 {
            (&mut self.left, &mut self.right)
        } else {
            (&mut self.right, &mut self.left)
        }
    }

    fn copy_selected(&mut self) {
        let (src, dst) = self.active_and_inactive();
        let Some(entry) = src.selected_entry().cloned() else {
            self.pending.message = Some("No item selected.".into());
            return;
        };
        let dest = dst.path.join(&entry.name);
        let result = if entry.is_dir {
            copy_dir_recursive(&entry.path, &dest)
        } else {
            fs::copy(&entry.path, &dest)
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        match result {
            Ok(()) => {
                self.pending.message =
                    Some(format!("Copied '{}' -> {}", entry.name, dst.path.display()));
                if self.active_pane == 0 {
                    self.right.refresh();
                } else {
                    self.left.refresh();
                }
            }
            Err(e) => self.pending.message = Some(format!("Copy failed: {e}")),
        }
    }

    fn move_selected(&mut self) {
        let (src, dst) = self.active_and_inactive();
        let Some(entry) = src.selected_entry().cloned() else {
            self.pending.message = Some("No item selected.".into());
            return;
        };
        let dest = dst.path.join(&entry.name);
        // fs::rename fails across volumes; fall back to copy+delete.
        let result = fs::rename(&entry.path, &dest)
            .map_err(|e| e.to_string())
            .or_else(|_| {
                if entry.is_dir {
                    copy_dir_recursive(&entry.path, &dest)?;
                    fs::remove_dir_all(&entry.path).map_err(|e| e.to_string())
                } else {
                    fs::copy(&entry.path, &dest)
                        .map(|_| ())
                        .map_err(|e| e.to_string())?;
                    fs::remove_file(&entry.path).map_err(|e| e.to_string())
                }
            });
        match result {
            Ok(()) => {
                self.pending.message =
                    Some(format!("Moved '{}' -> {}", entry.name, dest.display()));
                self.left.refresh();
                self.right.refresh();
            }
            Err(e) => self.pending.message = Some(format!("Move failed: {e}")),
        }
    }

    fn delete_selected(&mut self) {
        let pane = self.active_pane_mut();
        let Some(entry) = pane.selected_entry().cloned() else {
            self.pending.message = Some("No item selected.".into());
            return;
        };
        let result = if entry.is_dir {
            fs::remove_dir_all(&entry.path)
        } else {
            fs::remove_file(&entry.path)
        };
        match result {
            Ok(()) => {
                self.pending.message = Some(format!("Deleted '{}'", entry.name));
                self.active_pane_mut().refresh();
            }
            Err(e) => self.pending.message = Some(format!("Delete failed: {e}")),
        }
    }

    fn rename_selected(&mut self, new_name: String) {
        let pane = self.active_pane_mut();
        let Some(entry) = pane.selected_entry().cloned() else {
            self.pending.message = Some("No item selected.".into());
            return;
        };
        let new_name = new_name.trim().to_string();
        if new_name.is_empty() {
            self.pending.message = Some("Name cannot be empty.".into());
            return;
        }
        let dest = entry.path.parent().unwrap_or(&pane.path).join(&new_name);
        match fs::rename(&entry.path, &dest) {
            Ok(()) => {
                self.pending.message = Some(format!("Renamed '{}' -> '{}'", entry.name, new_name));
                self.active_pane_mut().refresh();
            }
            Err(e) => self.pending.message = Some(format!("Rename failed: {e}")),
        }
    }

    fn create_folder(&mut self, name: String) {
        let name = name.trim().to_string();
        if name.is_empty() {
            self.pending.message = Some("Folder name cannot be empty.".into());
            return;
        }
        let path = self.active_pane_mut().path.join(&name);
        match fs::create_dir(&path) {
            Ok(()) => {
                self.pending.message = Some(format!("Created folder '{name}'"));
                self.active_pane_mut().refresh();
            }
            Err(e) => self.pending.message = Some(format!("Create folder failed: {e}")),
        }
    }

    fn apply_event(&mut self, pane_index: usize, event: PaneEvent) {
        match event {
            PaneEvent::None => return,
            PaneEvent::GoUp => {
                self.active_pane = pane_index;
                self.pane_mut(pane_index).go_up();
            }
            PaneEvent::Refresh => {
                self.active_pane = pane_index;
                self.pane_mut(pane_index).refresh();
            }
            PaneEvent::Navigate(p) => {
                self.active_pane = pane_index;
                self.pane_mut(pane_index).navigate(p);
            }
            PaneEvent::Select(i) => {
                self.active_pane = pane_index;
                self.pane_mut(pane_index).selected = Some(i);
            }
            PaneEvent::Open(p) => {
                self.active_pane = pane_index;
                open_path(&p);
            }
            PaneEvent::PathSubmitted(p) => {
                self.active_pane = pane_index;
                let cleaned =
                    PathBuf::from(p.to_string_lossy().trim().trim_matches('"').to_string());
                if cleaned.exists() {
                    self.pane_mut(pane_index).navigate(cleaned);
                } else {
                    self.pane_mut(pane_index).error =
                        Some(format!("Path does not exist: {}", cleaned.display()));
                }
            }
        }
    }

    fn pane_mut(&mut self, index: usize) -> &mut Pane {
        if index == 0 {
            &mut self.left
        } else {
            &mut self.right
        }
    }
}

impl ToolModule for FileManagerModule {
    fn id(&self) -> &'static str {
        "file_manager"
    }
    fn name(&self) -> &'static str {
        "File Manager"
    }
    fn icon(&self) -> &'static str {
        "📂"
    }
    fn description(&self) -> &'static str {
        "Dual-pane browsing: copy, move, rename, delete."
    }

    fn on_activate(&mut self) {
        if !self.initialized {
            self.left.refresh();
            self.right.refresh();
            self.initialized = true;
        }
    }

    fn show(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        // Action bar
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Copy →")
                .on_hover_text("Copy selected item to the other pane")
                .clicked()
            {
                self.copy_selected();
            }
            if ui
                .button("Move →")
                .on_hover_text("Move selected item to the other pane")
                .clicked()
            {
                self.move_selected();
            }
            if ui.button("Rename").clicked() {
                if let Some(entry) = self.active_pane_ref().selected_entry() {
                    self.pending.rename = Some(entry.name.clone());
                } else {
                    self.pending.message = Some("No item selected.".into());
                }
            }
            if ui.button("Delete").clicked() {
                if self.active_pane_ref().selected_entry().is_some() {
                    self.pending.confirm_delete = true;
                } else {
                    self.pending.message = Some("No item selected.".into());
                }
            }
            if ui.button("New Folder").clicked() {
                self.pending.new_folder = Some(String::new());
            }
            if ui
                .button("Open")
                .on_hover_text("Open selected item with default app")
                .clicked()
            {
                if let Some(entry) = self.active_pane_ref().selected_entry().cloned() {
                    open_path(&entry.path);
                } else {
                    self.pending.message = Some("No item selected.".into());
                }
            }
            if ui
                .button("Reveal")
                .on_hover_text("Reveal current folder in Explorer")
                .clicked()
            {
                let p = self.active_pane_ref().path.clone();
                open_path(&p);
            }
            ui.separator();
            let target = if self.active_pane == 0 {
                "Left"
            } else {
                "Right"
            };
            ui.label(egui::RichText::new(format!("Active pane: {target}")).small());
        });

        // Drive shortcuts
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Drives:").small());
            for drive in available_drives() {
                let label = drive.to_string_lossy().to_string();
                if ui.small_button(&label).clicked() {
                    self.active_pane_mut().navigate(drive);
                }
            }
            if ui.small_button("Home").clicked() {
                if let Some(h) = home_dir() {
                    self.active_pane_mut().navigate(h);
                }
            }
        });

        if let Some(msg) = &self.pending.message.clone() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(msg).small());
                if ui.small_button("✕").clicked() {
                    self.pending.message = None;
                }
            });
        }

        ui.add_space(4.0);

        // Dual panes (borrow fields separately so the borrow checker is happy).
        let mut left_event = PaneEvent::None;
        let mut right_event = PaneEvent::None;
        let active = self.active_pane;
        ui.columns(2, |cols| {
            left_event = draw_pane(&mut cols[0], &mut self.left, active == 0, "Left pane");
            right_event = draw_pane(&mut cols[1], &mut self.right, active == 1, "Right pane");
        });
        self.apply_event(0, left_event);
        self.apply_event(1, right_event);

        // Rename dialog
        if let Some(mut name) = self.pending.rename.clone() {
            let mut close = false;
            let mut do_it = false;
            egui::Window::new("Rename")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label("New name:");
                    ui.add(egui::TextEdit::singleline(&mut name).desired_width(280.0));
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            do_it = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            self.pending.rename = Some(name.clone());
            if do_it {
                self.rename_selected(name);
                self.pending.rename = None;
            }
            if close {
                self.pending.rename = None;
            }
        }

        // New folder dialog
        if let Some(mut name) = self.pending.new_folder.clone() {
            let mut close = false;
            let mut do_it = false;
            egui::Window::new("New Folder")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label("Folder name:");
                    ui.add(egui::TextEdit::singleline(&mut name).desired_width(280.0));
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() {
                            do_it = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            self.pending.new_folder = Some(name.clone());
            if do_it {
                self.create_folder(name);
                self.pending.new_folder = None;
            }
            if close {
                self.pending.new_folder = None;
            }
        }

        // Delete confirmation
        if self.pending.confirm_delete {
            let target = self
                .active_pane_ref()
                .selected_entry()
                .map(|e| e.name.clone())
                .unwrap_or_default();
            let mut close = false;
            let mut do_it = false;
            egui::Window::new("Confirm Delete")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Delete '{target}'?"));
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 120, 120),
                        "This cannot be undone.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Delete").clicked() {
                            do_it = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if do_it {
                self.delete_selected();
                self.pending.confirm_delete = false;
            }
            if close {
                self.pending.confirm_delete = false;
            }
        }

        let path = self.active_pane_ref().path.display().to_string();
        let count = self.active_pane_ref().entries.len();
        status_bar(ui, format!("{path}  •  {count} items"));
    }
}

fn draw_pane(ui: &mut egui::Ui, pane: &mut Pane, is_active: bool, title: &str) -> PaneEvent {
    let mut event = PaneEvent::None;
    let stroke = if is_active {
        egui::Stroke::new(1.5_f32, ui.visuals().selection.stroke.color)
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };

    egui::Frame::group(ui.style())
        .stroke(stroke)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).strong());
                if is_active {
                    ui.label(
                        egui::RichText::new("(active)")
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                }
            });

            ui.horizontal(|ui| {
                if ui.button("⬆").on_hover_text("Up").clicked() {
                    event = PaneEvent::GoUp;
                }
                if ui.button("⟳").on_hover_text("Refresh").clicked() {
                    event = PaneEvent::Refresh;
                }
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut pane.edit_path)
                        .desired_width((ui.available_width() - 52.0).max(80.0))
                        .hint_text("Path..."),
                );
                let go = ui.button("Go").clicked();
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if go || enter {
                    event = PaneEvent::PathSubmitted(PathBuf::from(pane.edit_path.trim()));
                }
            });

            if let Some(err) = &pane.error {
                ui.colored_label(egui::Color32::from_rgb(230, 120, 120), err);
            }

            ui.separator();

            let avail = ui.available_height().max(120.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(avail)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Name").strong().small());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Modified").strong().small());
                            ui.add_space(120.0);
                            ui.label(egui::RichText::new("Size").strong().small());
                        });
                    });
                    ui.separator();

                    for (i, entry) in pane.entries.iter().enumerate() {
                        let is_selected = pane.selected == Some(i);
                        let icon = if entry.is_dir { "📁" } else { "📄" };
                        let size_text = if entry.is_dir {
                            "—".to_string()
                        } else {
                            format_size(entry.size)
                        };

                        let row_resp = ui
                            .horizontal(|ui| {
                                let resp = ui.selectable_label(
                                    is_selected,
                                    format!("{icon}  {}", entry.name),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            egui::RichText::new(&entry.modified)
                                                .small()
                                                .color(ui.visuals().weak_text_color()),
                                        );
                                        ui.add_space(20.0);
                                        ui.label(
                                            egui::RichText::new(size_text).small().monospace(),
                                        );
                                    },
                                );
                                resp
                            })
                            .inner;

                        if row_resp.clicked() {
                            event = PaneEvent::Select(i);
                        }
                        if row_resp.double_clicked() {
                            if entry.is_dir {
                                event = PaneEvent::Navigate(entry.path.clone());
                            } else {
                                event = PaneEvent::Open(entry.path.clone());
                            }
                        }
                    }
                });
        });

    event
}

fn read_dir_entries(path: &Path) -> Result<Vec<FsEntry>, String> {
    let rd = fs::read_dir(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let mut entries: Vec<FsEntry> = Vec::new();
    for item in rd {
        let item = match item {
            Ok(v) => v,
            Err(_) => continue,
        };
        let meta = match item.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let modified = meta
            .modified()
            .ok()
            .map(format_system_time)
            .unwrap_or_default();
        entries.push(FsEntry {
            name: display_name(&item.path()),
            path: item.path(),
            is_dir: meta.is_dir(),
            size: if meta.is_file() { meta.len() } else { 0 },
            modified,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

fn available_drives() -> Vec<PathBuf> {
    let mut drives = Vec::new();
    for letter in b'A'..=b'Z' {
        let p = PathBuf::from(format!("{}:\\", letter as char));
        if p.exists() {
            drives.push(p);
        }
    }
    drives
}

fn format_system_time(time: std::time::SystemTime) -> String {
    let dt: chrono::DateTime<chrono::Local> = time.into();
    dt.format("%Y-%m-%d %H:%M").to_string()
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        let target = dst.join(entry.file_name());
        if meta.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn open_path(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        // Explorer opens files with their default app and folders in Explorer.
        let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}
