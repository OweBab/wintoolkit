# WinToolkit

A lightweight, open-source, native Windows utility toolkit (MIT).

WinToolkit combines common Windows power-user utilities into one small native app with a modular, lazy-loaded architecture.

## Build

```bash
cargo run
```

## Release build (small binary)

```bash
cargo build --release
# binary: target/release/wintoolkit.exe
```

## Modules

- **File Manager** (working): dual-pane browse/copy/move/rename/delete
- **Instant Search** (working): background filename indexing + instant filter
- **Archive Manager** (placeholder): .zip / .7z extract & compress
- **Quick Utilities** (placeholder): always-on-top toggle, color picker, hotkeys
- **Disk Analyzer** (placeholder): folder size scan with visual breakdown
- **Folder Sync** (placeholder): one-way/two-way sync by size/mtime
- **Diff** (placeholder): side-by-side text compare + basic directory diff

## Design

- Native Rust + `eframe/egui` (no Electron, no webview)
- Modular `ToolModule` trait; only the active module renders
- Heavy work runs on worker threads via `mpsc` channels
- Background modules (e.g. hotkeys) are event-driven, not polling

## License

MIT
