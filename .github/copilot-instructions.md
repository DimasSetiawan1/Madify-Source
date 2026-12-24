# Project Instructions — Madify (`DimasSetiawan1/Madify-Source`)

## Project Overview
- **Repository:** `DimasSetiawan1/Madify-Source` (fork of `madriztra/Madify`).
- **Active branch:** `refactor/arsitektur`.
- **Stack:** Windows desktop web browser written in Rust. UI is rendered with GDI/GDI+, and web content is rendered with WebView2.
- **Build and test command (Windows MSVC):** `.\build.ps1 -Test`
- **CI workflow:** `.github/workflows/test.yml`

## Architecture and File Map
Primary event flow:
`Windows messages / WebView2 callbacks / background threads -> Ev -> queue -> drain() -> App::handle() -> repaint and sync()`

| Component | File(s) |
|---|---|
| Window setup and address bar shortcuts | `src/main.rs` |
| Application state, events, tab sleep policy (`SleepAction`) | `src/app.rs` |
| UI rendering | `src/ui.rs`, `src/ui_*.rs`, `src/gfx.rs` |
| WebView2 engine integration | `src/engine.rs` |
| Downloads, extensions, updates | `src/dl.rs`, `src/ext.rs`, `src/crx.rs`, `src/update.rs` |
| Localization (`id\|en\|es\|zh`) | `assets/lang.txt`, `src/lang.rs` |

## Engineering Conventions
- **State management:** Keep WebView2 callbacks and background threads decoupled from `App`. Route updates through `Ev` -> queue -> `drain()` -> `App::handle()`.
- **UI dialogs:** Implement menus and dialogs using `Modal`.
- **Data compatibility:** Preserve existing persistence formats for sessions, history, and settings.
- **Localization:** Add any new UI source file to the `include_str!` list in `src/lang.rs`. Check strings coming from arrays or variables manually against `assets/lang.txt` (`id|en|es|zh`).
- **Dependencies:** Prefer existing Cargo dependencies and the current UI framework. Discuss before introducing new crates or framework changes.
- **Git workflow:** Keep changes atomic (one logical change per commit). Wait for user confirmation before pushing to remote. Keep `google.json` untracked and out of commits.
- **Code quality:** Write complete, modular code without placeholder comments. Keep `ui.rs` split per page and keep download, extension, and update states in their dedicated structs.

## Performance and Memory Focus
- The Rust host process uses roughly 2–4 MB of RAM; most memory usage comes from **WebView2** renderer and GPU processes.
- Focus performance work on measured bottlenecks and WebView2 tab/engine lifecycle rather than speculative Rust micro-optimizations.
- Current WebView2 settings include `TrySuspend`, `Low` memory target, `--process-per-site`, and a 100 MB disk cache. Further flags (such as `--renderer-process-limit=4` via `MADIFY_ARGS`) should be benchmarked before adopting.
- Identified UI areas to measure before refactoring:
  1. `paint()` allocating a new bitmap on every frame.
  2. Animations invalidating and repainting the entire window.
  3. Animations using fixed steps instead of elapsed time.
  4. Session and history writes running on the UI thread.

## Current Working Context
- Reviewing and finalizing local changes: `Ctrl+Backspace` handling (selection, word end, URL, Unicode), active download assertion test, 7 translated shortcut labels in `assets/lang.txt`, and active tab indicator line across all tab types (web, Home, Settings, and built-in pages).
- Separating tab state out of `App` (`handle()` is currently ~470 lines) is deferred until the items above are verified and committed.
- Run `.\build.ps1 -Test` before preparing commits.
