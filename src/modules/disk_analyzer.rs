use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

use eframe::egui;

use crate::module::{status_bar, ToolModule};
use crate::util::fs::{format_size, home_dir};

#[derive(Clone)]
struct Node {
    name: String,
    size: u64,
    children: Vec<Node>,
}

enum ScanMsg {
    Done(Node),
    Error(String),
}

pub struct DiskAnalyzerModule {
    path: String,
    root: Option<Node>,
    rx: Option<Receiver<ScanMsg>>,
    scanning: bool,
    cancel: Arc<AtomicBool>,
    scanned_files: Arc<AtomicU64>,
    scanned_bytes: Arc<AtomicU64>,
    status: String,
}

impl DiskAnalyzerModule {
    pub fn new() -> Self {
        Self {
            path: home_dir()
                .unwrap_or_else(|| PathBuf::from("C:\\"))
                .to_string_lossy()
                .to_string(),
            root: None,
            rx: None,
            scanning: false,
            cancel: Arc::new(AtomicBool::new(false)),
            scanned_files: Arc::new(AtomicU64::new(0)),
            scanned_bytes: Arc::new(AtomicU64::new(0)),
            status: "Pick a folder and click Scan.".into(),
        }
    }

    fn start_scan(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.scanned_files = Arc::new(AtomicU64::new(0));
        self.scanned_bytes = Arc::new(AtomicU64::new(0));
        self.root = None;
        self.status = "Scanning...".into();
        self.scanning = true;

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let root = PathBuf::from(self.path.trim());
        let cancel = self.cancel.clone();
        let files = self.scanned_files.clone();
        let bytes = self.scanned_bytes.clone();

        thread::spawn(move || {
            if !root.exists() {
                let _ = tx.send(ScanMsg::Error(format!(
                    "Path does not exist: {}",
                    root.display()
                )));
                return;
            }
            match scan_dir(&root, &cancel, &files, &bytes) {
                Ok(node) => {
                    let _ = tx.send(ScanMsg::Done(node));
                }
                Err(e) => {
                    let _ = tx.send(ScanMsg::Error(e));
                }
            }
        });
    }

    fn poll(&mut self) {
        let mut done = None;
        let mut err = None;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    ScanMsg::Done(node) => done = Some(node),
                    ScanMsg::Error(e) => err = Some(e),
                }
            }
        }
        if let Some(node) = done {
            self.status = format!("Scan complete. Total: {}", format_size(node.size));
            self.root = Some(node);
            self.scanning = false;
            self.rx = None;
        }
        if let Some(e) = err {
            self.status = e;
            self.scanning = false;
            self.rx = None;
        }
    }
}

impl ToolModule for DiskAnalyzerModule {
    fn id(&self) -> &'static str {
        "disk_analyzer"
    }
    fn name(&self) -> &'static str {
        "Disk Analyzer"
    }
    fn icon(&self) -> &'static str {
        "📊"
    }
    fn description(&self) -> &'static str {
        "Scan folder sizes with a visual tree/bar breakdown."
    }

    fn show(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.poll();
        if self.scanning {
            ctx.request_repaint();
        }

        ui.horizontal(|ui| {
            ui.label("Path:");
            ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(420.0));
            if ui
                .button(if self.scanning { "Rescan" } else { "Scan" })
                .clicked()
            {
                self.start_scan();
            }
            if self.scanning && ui.button("Cancel").clicked() {
                self.cancel.store(true, Ordering::Relaxed);
                self.status = "Scan cancelled.".into();
                self.scanning = false;
                self.rx = None;
            }
            if self.root.is_some() && !self.scanning && ui.button("Clear").clicked() {
                self.root = None;
                self.status = "Cleared.".into();
            }
        });

        let files = self.scanned_files.load(Ordering::Relaxed);
        let bytes = self.scanned_bytes.load(Ordering::Relaxed);
        if self.scanning {
            ui.label(
                egui::RichText::new(format!("Scanning... {files} files, {}", format_size(bytes)))
                    .small(),
            );
        } else {
            ui.label(
                egui::RichText::new(&self.status)
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
        }
        ui.separator();

        if let Some(root) = &self.root {
            let total = root.size.max(1);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    show_node(ui, root, total, 0);
                });
        } else {
            ui.label("No scan results yet.");
        }

        status_bar(
            ui,
            "Tip: scan a specific folder for faster results. Large roots may take a while.",
        );
    }
}

fn show_node(ui: &mut egui::Ui, node: &Node, total: u64, depth: usize) {
    let pct = (node.size as f64 / total as f64) * 100.0;
    let label = format!("{} ({}, {:.1}%)", node.name, format_size(node.size), pct);
    if node.children.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 14.0);
            ui.label("•");
            ui.label(label);
        });
    } else {
        let id = ui.make_persistent_id(("disk_node", depth, &node.name, node.size));
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, depth < 1)
            .show_header(ui, |ui| {
                let bar_width = (ui.available_width() * 0.35).clamp(80.0, 260.0);
                ui.label(label);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(bar_width, 14.0), egui::Sense::hover());
                let fill = rect.width() * (pct as f32 / 100.0).clamp(0.0, 1.0);
                ui.painter()
                    .rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
                let mut fill_rect = rect;
                fill_rect.set_width(fill.max(1.0));
                ui.painter()
                    .rect_filled(fill_rect, 2.0, egui::Color32::from_rgb(90, 160, 255));
                ui.painter()
                    .rect_stroke(rect, 2.0, ui.visuals().widgets.noninteractive.bg_stroke);
            })
            .body(|ui| {
                for child in &node.children {
                    show_node(ui, child, total, depth + 1);
                }
            });
    }
}

fn scan_dir(
    path: &PathBuf,
    cancel: &AtomicBool,
    files_counter: &AtomicU64,
    bytes_counter: &AtomicU64,
) -> Result<Node, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    if cancel.load(Ordering::Relaxed) {
        return Err("Scan cancelled.".into());
    }

    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.is_file() {
        let size = meta.len();
        files_counter.fetch_add(1, Ordering::Relaxed);
        bytes_counter.fetch_add(size, Ordering::Relaxed);
        return Ok(Node {
            name,
            size,
            children: Vec::new(),
        });
    }
    if !meta.is_dir() {
        return Ok(Node {
            name,
            size: 0,
            children: Vec::new(),
        });
    }

    let mut children: Vec<Node> = Vec::new();
    let rd = match std::fs::read_dir(path) {
        Ok(r) => r,
        Err(_) => {
            return Ok(Node {
                name,
                size: 0,
                children,
            })
        }
    };
    for entry in rd {
        if cancel.load(Ordering::Relaxed) {
            return Err("Scan cancelled.".into());
        }
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let child_path = entry.path();
        match scan_dir(&child_path, cancel, files_counter, bytes_counter) {
            Ok(child) => children.push(child),
            Err(e) if e == "Scan cancelled." => return Err(e),
            Err(_) => continue,
        }
    }
    children.sort_by(|a, b| b.size.cmp(&a.size));
    let size = children.iter().map(|c| c.size).sum();
    Ok(Node {
        name,
        size,
        children,
    })
}
