use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui;
use walkdir::WalkDir;

use crate::module::{status_bar, ToolModule};

enum ArchiveMsg {
    Progress(String),
    Done(String),
    Error(String),
}

pub struct ArchiveModule {
    archive_path: String,
    source_folder: String,
    output_dir: String,
    status: String,
    rx: Option<Receiver<ArchiveMsg>>,
    running: bool,
}

impl ArchiveModule {
    pub fn new() -> Self {
        Self {
            archive_path: String::new(),
            source_folder: String::new(),
            output_dir: String::new(),
            status: "Ready. Pick an archive to extract, or a folder to compress.".into(),
            rx: None,
            running: false,
        }
    }

    fn poll(&mut self) {
        let mut done: Option<String> = None;
        let mut err: Option<String> = None;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    ArchiveMsg::Progress(s) => self.status = s,
                    ArchiveMsg::Done(s) => done = Some(s),
                    ArchiveMsg::Error(s) => err = Some(s),
                }
            }
        }
        if let Some(s) = done {
            self.status = s;
            self.running = false;
            self.rx = None;
        }
        if let Some(s) = err {
            self.status = s;
            self.running = false;
            self.rx = None;
        }
    }

    fn start_extract(&mut self) {
        if self.running { return; }
        let archive = PathBuf::from(self.archive_path.trim());
        let out = PathBuf::from(self.output_dir.trim());
        if !archive.exists() {
            self.status = "Archive file does not exist.".into();
            return;
        }
        if self.output_dir.trim().is_empty() {
            self.status = "Output folder is required.".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.running = true;
        self.status = "Extracting...".into();
        thread::spawn(move || {
            let res = extract_archive(&archive, &out, &tx);
            match res {
                Ok(count) => { let _ = tx.send(ArchiveMsg::Done(format!("Extracted {count} item(s) to {}", out.display()))); }
                Err(e) => { let _ = tx.send(ArchiveMsg::Error(format!("Extract failed: {e}"))); }
            }
        });
    }

    fn start_compress(&mut self, format: &str) {
        if self.running { return; }
        let src = PathBuf::from(self.source_folder.trim());
        let archive = PathBuf::from(self.archive_path.trim());
        if !src.is_dir() {
            self.status = "Source folder must be an existing directory.".into();
            return;
        }
        if self.archive_path.trim().is_empty() {
            self.status = "Archive path is required.".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.running = true;
        self.status = "Compressing...".into();
        let fmt = format.to_string();
        thread::spawn(move || {
            let res = match fmt.as_str() {
                "zip" => compress_zip(&src, &archive, &tx),
                "7z" => compress_7z(&src, &archive, &tx),
                _ => Err("Unsupported format".into()),
            };
            match res {
                Ok(count) => { let _ = tx.send(ArchiveMsg::Done(format!("Compressed {count} file(s) to {}", archive.display()))); }
                Err(e) => { let _ = tx.send(ArchiveMsg::Error(format!("Compress failed: {e}"))); }
            }
        });
    }
}

impl ToolModule for ArchiveModule {
    fn id(&self) -> &'static str { "archive" }
    fn name(&self) -> &'static str { "Archive Manager" }
    fn icon(&self) -> &'static str { "🗜" }
    fn description(&self) -> &'static str { "Compress and extract .zip and .7z archives." }

    fn show(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.poll();
        if self.running { ctx.request_repaint(); }

        ui.group(|ui| {
            ui.label(egui::RichText::new("Extract").strong());
            ui.horizontal(|ui| {
                ui.label("Archive:");
                ui.add(egui::TextEdit::singleline(&mut self.archive_path).desired_width(460.0).hint_text("C:\\path\\file.zip or .7z"));
            });
            ui.horizontal(|ui| {
                ui.label("Output: ");
                ui.add(egui::TextEdit::singleline(&mut self.output_dir).desired_width(460.0).hint_text("C:\\path\\output"));
            });
            if ui.add_enabled(!self.running, egui::Button::new("Extract")).clicked() {
                self.start_extract();
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Compress").strong());
            ui.horizontal(|ui| {
                ui.label("Source folder:");
                ui.add(egui::TextEdit::singleline(&mut self.source_folder).desired_width(430.0).hint_text("C:\\path\\folder"));
            });
            ui.horizontal(|ui| {
                ui.label("Output archive:");
                ui.add(egui::TextEdit::singleline(&mut self.archive_path).desired_width(420.0).hint_text("C:\\path\\archive.zip"));
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.running, egui::Button::new("Create .zip")).clicked() {
                    // ensure extension
                    if !self.archive_path.to_lowercase().ends_with(".zip") {
                        self.archive_path.push_str(".zip");
                    }
                    self.start_compress("zip");
                }
                if ui.add_enabled(!self.running, egui::Button::new("Create .7z")).clicked() {
                    if !self.archive_path.to_lowercase().ends_with(".7z") {
                        self.archive_path.push_str(".7z");
                    }
                    self.start_compress("7z");
                }
            });
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new(&self.status).small());
        status_bar(ui, "Supports .zip and .7z. Operations run on a background thread.");
    }
}

fn extract_archive(archive: &Path, out: &Path, tx: &mpsc::Sender<ArchiveMsg>) -> Result<usize, String> {
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let lower = archive.to_string_lossy().to_lowercase();
    if lower.ends_with(".zip") {
        extract_zip(archive, out, tx)
    } else if lower.ends_with(".7z") {
        extract_7z(archive, out, tx)
    } else {
        Err("Unsupported archive format (use .zip or .7z)".into())
    }
}

fn extract_zip(archive: &Path, out: &Path, tx: &mpsc::Sender<ArchiveMsg>) -> Result<usize, String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut count = 0usize;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else { continue; };
        let dest = out.join(enclosed);
        if entry.is_dir() {
            fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = dest.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            let mut outfile = File::create(&dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut outfile).map_err(|e| e.to_string())?;
            count += 1;
        }
        if i % 25 == 0 {
            let _ = tx.send(ArchiveMsg::Progress(format!("Extracting: {}", entry.name())));
        }
    }
    Ok(count)
}

fn extract_7z(archive: &Path, out: &Path, _tx: &mpsc::Sender<ArchiveMsg>) -> Result<usize, String> {
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    sevenz_rust::decompress_file(archive, out).map_err(|e| e.to_string())?;
    // sevenz-rust doesn't give a count; estimate by walking output (cheap enough).
    let count = WalkDir::new(out).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()).count();
    Ok(count)
}

fn compress_zip(src: &Path, archive: &Path, tx: &mpsc::Sender<ArchiveMsg>) -> Result<usize, String> {
    if let Some(parent) = archive.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let file = File::create(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut count = 0usize;

    for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        let rel = path.strip_prefix(src).unwrap_or(path);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if rel_str.is_empty() { continue; }
        if path.is_dir() {
            zip.add_directory(format!("{rel_str}/"), options).map_err(|e| e.to_string())?;
        } else if path.is_file() {
            zip.start_file(rel_str.clone(), options).map_err(|e| e.to_string())?;
            let mut f = File::open(path).map_err(|e| e.to_string())?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            zip.write_all(&buf).map_err(|e| e.to_string())?;
            count += 1;
            if count % 25 == 0 {
                let _ = tx.send(ArchiveMsg::Progress(format!("Compressing: {rel_str}")));
            }
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(count)
}

fn compress_7z(src: &Path, archive: &Path, _tx: &mpsc::Sender<ArchiveMsg>) -> Result<usize, String> {
    if let Some(parent) = archive.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    sevenz_rust::compress_to_path(src, archive).map_err(|e| e.to_string())?;
    let count = WalkDir::new(src).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()).count();
    Ok(count)
}
