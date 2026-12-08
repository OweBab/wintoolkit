# Contributing to WinToolkit

Thanks for your interest in contributing.

## Goals

WinToolkit aims to stay:

- **Lightweight** (small binary, low idle resource usage)
- **Native** (no Electron/webview)
- **Modular** (features behind the `ToolModule` interface)
- **Safe and predictable** (especially for file operations)

## Getting started

1. Install the Rust stable toolchain via [rustup](https://rustup.rs/).
2. Clone the repository.
3. Run the app locally:

```bash
cargo run
```

## Development guidelines

- Keep changes focused and easy to review.
- Prefer simple, dependency-light solutions.
- Do not block the UI thread with filesystem/network/heavy compute work; use worker threads and channels.
- For destructive actions (delete/sync/overwrite), prefer preview + confirmation.
- Follow existing code style and module patterns.

## Quality checks

Before opening a PR, run:

```bash
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo build
```

## Pull requests

- Describe the problem and the approach.
- Include screenshots/GIFs for UI changes when practical.
- Note any tradeoffs (performance, memory, dependencies).
- Keep PRs small when possible.

## Reporting issues

When reporting a bug, include:

- Windows version
- steps to reproduce
- expected vs. actual behavior
- logs/errors (if available)
