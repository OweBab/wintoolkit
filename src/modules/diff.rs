use std::path::PathBuf;

use eframe::egui;
use similar::{ChangeTag, TextDiff};

use crate::module::{status_bar, ToolModule};

#[derive(Clone)]
struct DiffLine {
    tag: ChangeTag,
    text: String,
}

#[derive(Clone)]
struct DirEntry {
    rel: String,
    left_size: Option<u64>,
    right_size: Option<u64>,
    status: &'static str,
}

pub struct DiffModule {
    left_path: String,
    right_path: String,
    mode_text: bool,
    lines: Vec<DiffLine>,
    dir_entries: Vec<DirEntry>,
    status: String,
    summary: String,
}

impl DiffModule {
    pub fn new() -> Self {
        Self {
            left_path: String::new(),
            right_path: String::new(),
            mode_text: true,
            lines: Vec::new(),
            dir_entries: Vec::new(),
            status: "Load two files or two folders to compare.".into(),
            summary: String::new(),
        }
    }

    fn load_text_diff(&mut self) {
        self.lines.clear();
        self.dir_entries.clear();
        let left = PathBuf::from(self.left_path.trim());
        let right = PathBuf::from(self.right_path.trim());
        let ltext = match std::fs::read_to_string(&left) {
            Ok(s) => s,
            Err(e) => {
                self.status = format!("Left read failed: {e}");
                return;
            }
        };
        let rtext = match std::fs::read_to_string(&right) {
            Ok(s) => s,
            Err(e) => {
                self.status = format!("Right read failed: {e}");
                return;
            }
        };
        let diff = TextDiff::from_lines(&ltext, &rtext);
        let mut adds = 0usize;
        let mut dels = 0usize;
        let mut same = 0usize;
        for change in diff.iter_all_changes() {
            let tag = change.tag();
            let text = change
                .value()
                .trim_end_matches(&['\r', '\n'][..])
                .to_string();
            match tag {
                ChangeTag::Insert => adds += 1,
                ChangeTag::Delete => dels += 1,
                ChangeTag::Equal => same += 1,
            }
            self.lines.push(DiffLine { tag, text });
        }
        self.summary = format!("{same} unchanged, {adds} added, {dels} removed");
        self.status = "Text diff computed.".into();
    }

    fn load_dir_diff(&mut self) {
        self.lines.clear();
        self.dir_entries.clear();
        let left = PathBuf::from(self.left_path.trim());
        let right = PathBuf::from(self.right_path.trim());
        if !left.is_dir() || !right.is_dir() {
            self.status = "For directory diff, both paths must be folders.".into();
            return;
        }
        let mut map: std::collections::BTreeMap<String, (Option<u64>, Option<u64>)> =
            std::collections::BTreeMap::new();
        collect_files(&left, &left, &mut map, true);
        collect_files(&right, &right, &mut map, false);

        let mut same = 0usize;
        let mut diff = 0usize;
        let mut left_only = 0usize;
        let mut right_only = 0usize;
        for (rel, (ls, rs)) in map {
            let status = match (ls, rs) {
                (Some(a), Some(b)) if a == b => {
                    same += 1;
                    "same"
                }
                (Some(_), Some(_)) => {
                    diff += 1;
                    "different"
                }
                (Some(_), None) => {
                    left_only += 1;
                    "left only"
                }
                (None, Some(_)) => {
                    right_only += 1;
                    "right only"
                }
                (None, None) => "unknown",
            };
            self.dir_entries.push(DirEntry {
                rel,
                left_size: ls,
                right_size: rs,
                status,
            });
        }
        self.summary = format!(
            "{same} same, {diff} different, {left_only} left-only, {right_only} right-only"
        );
        self.status = "Directory diff computed.".into();
    }
}

impl ToolModule for DiffModule {
    fn id(&self) -> &'static str {
        "diff"
    }
    fn name(&self) -> &'static str {
        "Diff"
    }
    fn icon(&self) -> &'static str {
        "📝"
    }
    fn description(&self) -> &'static str {
        "Side-by-side text comparison and basic directory diff."
    }

    fn show(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.mode_text, true, "Text diff");
            ui.selectable_value(&mut self.mode_text, false, "Directory diff");
        });

        ui.horizontal(|ui| {
            ui.label("Left:");
            ui.add(
                egui::TextEdit::singleline(&mut self.left_path)
                    .desired_width(300.0)
                    .hint_text("C:\\path\\left.txt"),
            );
            ui.label("Right:");
            ui.add(
                egui::TextEdit::singleline(&mut self.right_path)
                    .desired_width(300.0)
                    .hint_text("C:\\path\\right.txt"),
            );
            if ui.button("Compare").clicked() {
                if self.mode_text {
                    self.load_text_diff();
                } else {
                    self.load_dir_diff();
                }
            }
            if ui.button("Swap").clicked() {
                std::mem::swap(&mut self.left_path, &mut self.right_path);
                self.status = "Swapped left/right.".into();
            }
            if ui.button("Clear").clicked() {
                self.lines.clear();
                self.dir_entries.clear();
                self.summary.clear();
                self.status = "Cleared.".into();
            }
        });

        ui.label(egui::RichText::new(&self.status).small());
        if !self.summary.is_empty() {
            ui.label(
                egui::RichText::new(&self.summary)
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
        }
        ui.separator();

        if self.mode_text {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for line in &self.lines {
                        let (prefix, color) = match line.tag {
                            ChangeTag::Equal => ("  ", ui.visuals().text_color()),
                            ChangeTag::Insert => ("+ ", egui::Color32::from_rgb(120, 210, 120)),
                            ChangeTag::Delete => ("- ", egui::Color32::from_rgb(230, 120, 120)),
                        };
                        ui.colored_label(color, format!("{prefix}{}", line.text));
                    }
                    if self.lines.is_empty() {
                        ui.label("No diff loaded.");
                    }
                });
        } else {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("dir_diff_grid")
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong("Status");
                            ui.strong("Relative path");
                            ui.strong("Left size");
                            ui.strong("Right size");
                            ui.end_row();
                            for e in &self.dir_entries {
                                let color = match e.status {
                                    "same" => ui.visuals().text_color(),
                                    "different" => egui::Color32::from_rgb(240, 190, 90),
                                    "left only" => egui::Color32::from_rgb(230, 120, 120),
                                    "right only" => egui::Color32::from_rgb(120, 210, 120),
                                    _ => ui.visuals().text_color(),
                                };
                                ui.colored_label(color, e.status);
                                ui.label(&e.rel);
                                ui.label(
                                    e.left_size
                                        .map(|v| v.to_string())
                                        .unwrap_or_else(|| "-".into()),
                                );
                                ui.label(
                                    e.right_size
                                        .map(|v| v.to_string())
                                        .unwrap_or_else(|| "-".into()),
                                );
                                ui.end_row();
                            }
                        });
                    if self.dir_entries.is_empty() {
                        ui.label("No directory diff loaded.");
                    }
                });
        }

        status_bar(ui, "Text diff uses line-based comparison. Directory diff compares relative paths and file sizes.");
    }
}

fn collect_files(
    base: &PathBuf,
    dir: &PathBuf,
    map: &mut std::collections::BTreeMap<String, (Option<u64>, Option<u64>)>,
    is_left: bool,
) {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() {
            collect_files(base, &path, map, is_left);
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let size = meta.len();
            let slot = map.entry(rel).or_insert((None, None));
            if is_left {
                slot.0 = Some(size);
            } else {
                slot.1 = Some(size);
            }
        }
    }
}
