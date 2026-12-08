use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

use eframe::egui;

use crate::module::{status_bar, ToolModule};
use crate::util::fs::home_dir;

struct IndexState {
    entries: Vec<String>,       // full path
    entries_lower: Vec<String>, // lowercase for case-insensitive matching
}

enum IndexMsg {
    Batch(Vec<String>),
    Done,
}

pub struct SearchModule {
    query: String,
    results: Vec<usize>, // indices into index.entries
    index: IndexState,
    rx: Option<Receiver<IndexMsg>>,
    indexing: bool,
    indexed_count: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    status: String,
    root: String,
    max_results: usize,
    filename_only: bool,
}

impl SearchModule {
    pub fn new() -> Self {
        let default_root = home_dir()
            .unwrap_or_else(|| PathBuf::from("C:\\"))
            .to_string_lossy()
            .to_string();
        Self {
            query: String::new(),
            results: Vec::new(),
            index: IndexState {
                entries: Vec::new(),
                entries_lower: Vec::new(),
            },
            rx: None,
            indexing: false,
            indexed_count: Arc::new(AtomicUsize::new(0)),
            cancel: Arc::new(AtomicBool::new(false)),
            status: "Not indexed. Choose a root and click Index.".into(),
            root: default_root,
            max_results: 500,
            filename_only: false,
        }
    }

    fn start_indexing(&mut self) {
        // Cancel any existing index run.
        self.cancel.store(true, Ordering::Relaxed);

        self.index.entries.clear();
        self.index.entries_lower.clear();
        self.results.clear();
        self.indexed_count = Arc::new(AtomicUsize::new(0));
        self.cancel = Arc::new(AtomicBool::new(false));

        let (tx, rx) = mpsc::channel::<IndexMsg>();
        self.rx = Some(rx);
        self.indexing = true;
        self.status = "Indexing...".into();

        let root = self.root.clone();
        let cancel = self.cancel.clone();
        let counter = self.indexed_count.clone();

        thread::spawn(move || {
            let mut batch: Vec<String> = Vec::with_capacity(1024);
            for entry in walkdir::WalkDir::new(&root).follow_links(false).into_iter() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let entry = match entry {
                    Ok(e) => e,
                    Err(_) => continue, // skip permission-denied / transient errors
                };
                batch.push(entry.path().to_string_lossy().to_string());
                if batch.len() >= 1024 {
                    counter.fetch_add(batch.len(), Ordering::Relaxed);
                    if tx
                        .send(IndexMsg::Batch(std::mem::take(&mut batch)))
                        .is_err()
                    {
                        return;
                    }
                    batch = Vec::with_capacity(1024);
                }
            }
            if !batch.is_empty() {
                counter.fetch_add(batch.len(), Ordering::Relaxed);
                let _ = tx.send(IndexMsg::Batch(batch));
            }
            let _ = tx.send(IndexMsg::Done);
        });
    }

    fn poll_index(&mut self) {
        let mut finished = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(IndexMsg::Batch(paths)) => {
                        for s in paths {
                            let lower = s.to_lowercase();
                            self.index.entries.push(s);
                            self.index.entries_lower.push(lower);
                        }
                    }
                    Ok(IndexMsg::Done) => {
                        finished = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
        }
        if finished {
            self.indexing = false;
            self.status = format!("Indexed {} items.", self.index.entries.len());
            self.rx = None;
            self.refresh_results();
        }
    }

    fn refresh_results(&mut self) {
        self.results.clear();
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return;
        }
        // Simple substring scan. Fast enough for hundreds of thousands of paths in release.
        // Upgrade path: trigram index or NTFS MFT (USN journal) for Everything-like scale.
        for (i, lower) in self.index.entries_lower.iter().enumerate() {
            let haystack = if self.filename_only {
                std::path::Path::new(lower)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(lower)
            } else {
                lower.as_str()
            };
            if haystack.contains(&q) {
                self.results.push(i);
                if self.results.len() >= self.max_results {
                    break;
                }
            }
        }
    }
}

impl ToolModule for SearchModule {
    fn id(&self) -> &'static str {
        "search"
    }
    fn name(&self) -> &'static str {
        "Instant Search"
    }
    fn icon(&self) -> &'static str {
        "🔎"
    }
    fn description(&self) -> &'static str {
        "Background filename indexing and instant search."
    }

    fn show(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.poll_index();
        if self.indexing {
            ctx.request_repaint(); // keep polling the worker channel while indexing
        }

        ui.horizontal(|ui| {
            ui.label("Root:");
            ui.add(
                egui::TextEdit::singleline(&mut self.root)
                    .desired_width(420.0)
                    .hint_text("C:\\Users\\you"),
            );
            if ui
                .button(if self.indexing { "Re-index" } else { "Index" })
                .clicked()
            {
                self.start_indexing();
            }
            if self.indexing && ui.button("Cancel").clicked() {
                self.cancel.store(true, Ordering::Relaxed);
            }
            if !self.index.entries.is_empty()
                && !self.indexing
                && ui.button("Clear index").clicked()
            {
                self.index.entries.clear();
                self.index.entries_lower.clear();
                self.results.clear();
                self.status = "Index cleared (memory released).".into();
            }
        });

        ui.horizontal(|ui| {
            ui.label("Search:");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width((ui.available_width() - 220.0).max(100.0))
                    .hint_text("Type to filter indexed paths (case-insensitive substring)"),
            );
            if resp.changed() {
                self.refresh_results();
            }
            if ui
                .checkbox(&mut self.filename_only, "Filename only")
                .changed()
            {
                self.refresh_results();
            }
        });

        let count = self.indexed_count.load(Ordering::Relaxed);
        let status = if self.indexing {
            format!("Indexing... {count} items found so far")
        } else {
            self.status.clone()
        };
        ui.label(
            egui::RichText::new(status)
                .small()
                .color(ui.visuals().weak_text_color()),
        );
        ui.separator();

        if self.query.trim().is_empty() {
            ui.label(
                "Enter a query to see results. Double-click a result to reveal it in Explorer.",
            );
        } else {
            ui.label(
                egui::RichText::new(format!(
                    "{} result(s) (max {})",
                    self.results.len(),
                    self.max_results
                ))
                .small(),
            );

            let row_h = 22.0;
            let total = self.results.len();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, row_h, total, |ui, range| {
                    for row in range {
                        let idx = self.results[row];
                        if let Some(path) = self.index.entries.get(idx) {
                            let resp = ui.add(
                                egui::Label::new(path.as_str())
                                    .sense(egui::Sense::click())
                                    .truncate(true),
                            );
                            if resp.double_clicked() {
                                reveal_in_explorer(path);
                            }
                            resp.on_hover_text("Double-click to reveal in Explorer");
                        }
                    }
                });
        }

        status_bar(
            ui,
            "Starter index uses walkdir on a worker thread. Upgrade path: NTFS MFT/USN journal reader for Everything-like speed.",
        );
    }
}

fn reveal_in_explorer(path: &str) {
    #[cfg(target_os = "windows")]
    {
        let p = std::path::Path::new(path);
        if p.is_dir() {
            let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
        } else {
            // /select,<path> opens Explorer with the item selected.
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{path}"))
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let p = std::path::Path::new(path);
        let target = if p.is_dir() {
            p
        } else {
            p.parent().unwrap_or(p)
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}
