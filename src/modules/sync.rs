use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::SystemTime;

use eframe::egui;

use crate::module::{status_bar, ToolModule};

#[derive(Clone, Debug)]
struct FileInfo {
    size: u64,
    modified: SystemTime,
}

#[derive(Clone, Debug)]
enum ActionKind {
    CopyToTarget,
    CopyToSource,
    DeleteTarget,
    Conflict,
}

#[derive(Clone, Debug)]
struct SyncAction {
    rel: String,
    kind: ActionKind,
    reason: String,
}

enum SyncMsg {
    Progress(String),
    Done(String),
}

pub struct SyncModule {
    source: String,
    target: String,
    one_way: bool,
    allow_delete: bool,
    plan: Vec<SyncAction>,
    status: String,
    rx: Option<Receiver<SyncMsg>>,
    running: bool,
}

impl SyncModule {
    pub fn new() -> Self {
        Self {
            source: String::new(),
            target: String::new(),
            one_way: true,
            allow_delete: false,
            plan: Vec::new(),
            status: "Set source/target, then Preview.".into(),
            rx: None,
            running: false,
        }
    }

    fn build_plan(&mut self) {
        self.plan.clear();
        let src = PathBuf::from(self.source.trim());
        let dst = PathBuf::from(self.target.trim());
        if !src.is_dir() {
            self.status = "Source must be an existing folder.".into();
            return;
        }
        if !dst.is_dir() {
            self.status = "Target must be an existing folder.".into();
            return;
        }

        let left = scan_files(&src);
        let right = scan_files(&dst);
        let mut keys: Vec<String> = left.keys().cloned().collect();
        for k in right.keys() {
            if !left.contains_key(k) {
                keys.push(k.clone());
            }
        }
        keys.sort();
        keys.dedup();

        for rel in keys {
            match (left.get(&rel), right.get(&rel)) {
                (Some(_l), None) => self.plan.push(SyncAction {
                    rel: rel.clone(),
                    kind: ActionKind::CopyToTarget,
                    reason: "exists only in source".into(),
                }),
                (None, Some(_)) => {
                    if self.one_way {
                        if self.allow_delete {
                            self.plan.push(SyncAction {
                                rel: rel.clone(),
                                kind: ActionKind::DeleteTarget,
                                reason: "exists only in target (mirror delete)".into(),
                            });
                        }
                    } else {
                        self.plan.push(SyncAction {
                            rel: rel.clone(),
                            kind: ActionKind::CopyToSource,
                            reason: "exists only in target".into(),
                        });
                    }
                }
                (Some(l), Some(r)) => {
                    if l.size == r.size && l.modified == r.modified {
                        continue;
                    }
                    // Different: pick newer by mtime; if same mtime but different size, conflict in two-way.
                    if l.modified > r.modified {
                        self.plan.push(SyncAction {
                            rel: rel.clone(),
                            kind: ActionKind::CopyToTarget,
                            reason: "source is newer".into(),
                        });
                    } else if r.modified > l.modified {
                        if self.one_way {
                            self.plan.push(SyncAction {
                                rel: rel.clone(),
                                kind: ActionKind::CopyToTarget,
                                reason: "target differs (one-way enforces source)".into(),
                            });
                        } else {
                            self.plan.push(SyncAction {
                                rel: rel.clone(),
                                kind: ActionKind::CopyToSource,
                                reason: "target is newer".into(),
                            });
                        }
                    } else {
                        // same mtime, different size
                        if self.one_way {
                            self.plan.push(SyncAction {
                                rel: rel.clone(),
                                kind: ActionKind::CopyToTarget,
                                reason: "size differs (one-way enforces source)".into(),
                            });
                        } else {
                            self.plan.push(SyncAction {
                                rel: rel.clone(),
                                kind: ActionKind::Conflict,
                                reason: "same mtime but different size".into(),
                            });
                        }
                    }
                }
                (None, None) => {}
            }
        }

        self.status = format!("Preview ready: {} action(s).", self.plan.len());
    }

    fn apply_plan(&mut self) {
        if self.running {
            return;
        }
        let src = PathBuf::from(self.source.trim());
        let dst = PathBuf::from(self.target.trim());
        if !src.is_dir() || !dst.is_dir() {
            self.status = "Source and target must be existing folders.".into();
            return;
        }
        let plan = self.plan.clone();
        if plan.is_empty() {
            self.status = "Nothing to do.".into();
            return;
        }

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.running = true;
        self.status = "Sync running...".into();

        thread::spawn(move || {
            let mut done = 0usize;
            let mut errors = 0usize;
            for action in &plan {
                let result = match action.kind {
                    ActionKind::CopyToTarget => {
                        let from = src.join(&action.rel);
                        let to = dst.join(&action.rel);
                        copy_file_with_dirs(&from, &to)
                    }
                    ActionKind::CopyToSource => {
                        let from = dst.join(&action.rel);
                        let to = src.join(&action.rel);
                        copy_file_with_dirs(&from, &to)
                    }
                    ActionKind::DeleteTarget => {
                        let target = dst.join(&action.rel);
                        fs::remove_file(&target).map_err(|e| e.to_string())
                    }
                    ActionKind::Conflict => {
                        errors += 1;
                        let _ = tx.send(SyncMsg::Progress(format!(
                            "Conflict skipped: {}",
                            action.rel
                        )));
                        continue;
                    }
                };
                match result {
                    Ok(()) => {
                        done += 1;
                        let _ = tx.send(SyncMsg::Progress(format!("OK: {}", action.rel)));
                    }
                    Err(e) => {
                        errors += 1;
                        let _ = tx.send(SyncMsg::Progress(format!("ERR: {} ({e})", action.rel)));
                    }
                }
            }
            let _ = tx.send(SyncMsg::Done(format!(
                "Sync finished. {done} succeeded, {errors} errors/conflicts."
            )));
        });
    }

    fn poll(&mut self) {
        let mut finished: Option<String> = None;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    SyncMsg::Progress(s) => self.status = s,
                    SyncMsg::Done(s) => finished = Some(s),
                }
            }
        }
        if let Some(s) = finished {
            self.status = s;
            self.running = false;
            self.rx = None;
        }
    }
}

impl ToolModule for SyncModule {
    fn id(&self) -> &'static str {
        "sync"
    }
    fn name(&self) -> &'static str {
        "Folder Sync"
    }
    fn icon(&self) -> &'static str {
        "🔁"
    }
    fn description(&self) -> &'static str {
        "One-way/two-way sync by size and modified time."
    }

    fn show(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.poll();
        if self.running {
            ctx.request_repaint();
        }

        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label("Source:");
                ui.add(egui::TextEdit::singleline(&mut self.source).desired_width(460.0));
            });
            ui.horizontal(|ui| {
                ui.label("Target:");
                ui.add(egui::TextEdit::singleline(&mut self.target).desired_width(460.0));
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.one_way, true, "One-way (mirror source -> target)");
                ui.selectable_value(&mut self.one_way, false, "Two-way");
                if self.one_way {
                    ui.checkbox(
                        &mut self.allow_delete,
                        "Allow deleting extra files in target",
                    );
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Preview").clicked() {
                    self.build_plan();
                }
                if ui.button("Apply Sync").clicked() {
                    self.apply_plan();
                }
                if ui.button("Create target folder").clicked() {
                    let dst = PathBuf::from(self.target.trim());
                    if dst.as_os_str().is_empty() {
                        self.status = "Target path is empty.".into();
                    } else {
                        match std::fs::create_dir_all(&dst) {
                            Ok(()) => {
                                self.status = format!("Created target folder: {}", dst.display())
                            }
                            Err(e) => self.status = format!("Failed to create target: {e}"),
                        }
                    }
                }
                if ui.button("Clear plan").clicked() {
                    self.plan.clear();
                    self.status = "Plan cleared.".into();
                }
            });
        });

        ui.label(egui::RichText::new(&self.status).small());
        ui.separator();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("sync_plan_grid")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong("Action");
                        ui.strong("Path");
                        ui.strong("Reason");
                        ui.end_row();
                        for a in &self.plan {
                            let (label, color) = match a.kind {
                                ActionKind::CopyToTarget => {
                                    ("copy -> target", egui::Color32::from_rgb(120, 210, 120))
                                }
                                ActionKind::CopyToSource => {
                                    ("copy -> source", egui::Color32::from_rgb(120, 180, 255))
                                }
                                ActionKind::DeleteTarget => {
                                    ("delete target", egui::Color32::from_rgb(230, 120, 120))
                                }
                                ActionKind::Conflict => {
                                    ("conflict", egui::Color32::from_rgb(240, 190, 90))
                                }
                            };
                            ui.colored_label(color, label);
                            ui.label(&a.rel);
                            ui.label(&a.reason);
                            ui.end_row();
                        }
                    });
                if self.plan.is_empty() {
                    ui.label("No planned actions.");
                }
            });

        status_bar(ui, "Preview before applying. Deletions only happen in one-way mode when explicitly enabled.");
    }
}

fn scan_files(root: &Path) -> BTreeMap<String, FileInfo> {
    let mut map = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                map.insert(
                    rel,
                    FileInfo {
                        size: meta.len(),
                        modified,
                    },
                );
            }
        }
    }
    map
}

fn copy_file_with_dirs(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::copy(from, to).map(|_| ()).map_err(|e| e.to_string())
}
