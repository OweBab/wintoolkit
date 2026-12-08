# WinToolkit

WinToolkit is a lightweight, native Windows utility suite that brings common power-user tools into one fast, modular desktop app.

Built with **Rust + eframe/egui** (no Electron, no webview), it focuses on small binaries, low idle resource usage, and a clean architecture that makes it easy to extend.

## Highlights

- **Native & lightweight** — single desktop binary, no bundled browser runtime
- **Modular by design** — each tool is a self-contained module behind a common trait
- **Lazy resource usage** — only the active module renders; heavy state can be released when inactive
- **Worker-threaded tasks** — indexing/scans run off the UI thread via channels
- **Open source** — MIT licensed

## Included modules

| Module | Status | Description |
|---|---|---|
| File Manager | **Working** | Dual-pane browsing with copy, move, rename, delete, and folder creation |
| Instant Search | **Working** | Background filename indexing with instant case-insensitive filtering |
| Archive Manager | **Working** | Compress/extract `.zip` and `.7z` archives on a background thread |
| Quick Utilities | **Working** | Always-on-top toggle and screen color picker (Windows hotkeys supported) |
| Disk Analyzer | **Working** | Folder size scanning with a visual size breakdown |
| Folder Sync | **Working** | One-way/two-way sync preview/apply based on size and modified time |
| Diff | **Working** | Line-based text diff and basic directory diff |

## Tech stack

- **Language:** Rust (stable)
- **UI:** [`eframe`](https://github.com/emilk/egui/tree/master/crates/eframe) / [`egui`](https://github.com/emilk/egui) (immediate-mode native GUI)
- **Filesystem indexing:** [`walkdir`](https://crates.io/crates/walkdir)
- **Time formatting:** [`chrono`](https://crates.io/crates/chrono)

### Why this stack

- **Small footprint:** native compiled binary with no GC/runtime and no embedded browser.
- **Low overhead UI:** immediate-mode rendering avoids a retained widget tree.
- **Safe systems code:** Rust reduces memory-safety risks in file operations.
- **Extensible:** new tools implement the `ToolModule` trait and plug into the shell.

## Getting started

### Prerequisites

- Windows 10/11
- [Rust toolchain](https://rustup.rs/) (stable)

### Run in development

```bash
cargo run
```

### Build a release binary

```bash
cargo build --release
```

The executable will be at:

```text
target/release/wintoolkit.exe
```

### Recommended release profile

The project includes a size-oriented release profile in `Cargo.toml`:

```toml
[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

Use `opt-level = "3"` instead if you prefer maximum runtime performance over binary size.

## Project structure

```text
src/
├── main.rs                 # App entry point / window bootstrap
├── app.rs                  # Unified shell (sidebar + module lifecycle/routing)
├── module.rs               # ToolModule trait and shared UI helpers
├── modules/
│   ├── mod.rs
│   ├── file_manager.rs     # Dual-pane file manager (working)
│   ├── search.rs           # Indexed filename search (working)
│   ├── archive.rs          # Archive module (placeholder)
│   ├── quick_utils.rs      # Hotkeys/utilities module (placeholder)
│   ├── disk_analyzer.rs    # Disk analyzer module (placeholder)
│   ├── sync.rs             # Folder sync module (placeholder)
│   └── diff.rs             # Diff module (placeholder)
└── util/
    ├── mod.rs
    └── fs.rs               # Shared filesystem/display helpers
```

## Architecture

WinToolkit uses a simple plugin-style internal architecture:

- `ToolModule` defines the module contract (`id`, `name`, `icon`, `description`, lifecycle hooks, and `show`).
- `WinToolkitApp` owns the module list, handles sidebar navigation, and routes rendering to the active module.
- `on_activate` / `on_deactivate` allow modules to initialize or release heavy state.
- `is_background` / `background_tick` support lightweight always-on modules (e.g., global hotkeys) without polling.

This keeps the shell stable while allowing features to be developed independently.

## Roadmap

- [ ] NTFS MFT/USN-based indexing option for Everything-like search performance
- [ ] Archive extraction/compression (`zip`, `7z`) with progress reporting
- [ ] Global hotkey daemon (always-on-top, color picker) using Win32 event loops
- [ ] Disk analyzer scan worker with treemap/bar visualization
- [ ] Folder sync preview + conflict resolution workflow
- [ ] Text/directory diff engine (`similar` crate) with colored results
- [ ] Config persistence and per-module settings
- [ ] Tests and CI quality gates

## Development notes

- Keep modules focused and lightweight.
- Run expensive work on background threads; never block the UI thread.
- Prefer clear, explicit file operations (preview/confirmation before destructive actions).
- Avoid adding heavy dependencies unless they provide clear value.

## Contributing

Contributions are welcome. A good first PR can be:

- a bug fix in the File Manager or Search modules
- a new module implementation behind the existing `ToolModule` interface
- documentation or UX improvements

Please see [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## License

Distributed under the [MIT License](LICENSE).
