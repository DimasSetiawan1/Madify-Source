<p align="center"><img src="assets/icon.png" width="112" alt="Madify icon"></p>

<h1 align="center">Madify</h1>

<p align="center"><b>Source code of Madify — a lightweight web browser for Windows 10 and 11, written in Rust.</b></p>

<p align="center">
  <a href="https://github.com/madriztra/Madify/releases/latest"><b>Download</b></a>
  &nbsp;·&nbsp; <a href="https://getmadify.github.io/">Website</a>
  &nbsp;·&nbsp; <a href="https://github.com/madriztra/Madify">Releases &amp; issues</a>
  &nbsp;·&nbsp; <a href="#contributing">Contributing</a>
</p>

Madify is a free, lightweight web browser for Windows. The whole app — window, tabs, menus, settings, home page — is native Rust, about 1.4 MB. Web pages are rendered by Microsoft's WebView2 (Chromium), which Windows 11 already includes, and the web engine only starts when you open a website.

This repository holds the full source. Releases, the download, documentation, and the issue tracker live in the [madriztra/Madify](https://github.com/madriztra/Madify) repository.

## Build

You need [Rust](https://rustup.rs/) with the MSVC toolchain on 64-bit Windows.

```powershell
.\build.ps1 -Test
```

This runs the tests and writes `Madify.exe` and `Madify-Setup.exe` to `dist\`. Drop `-Test` to skip the tests. To build just the browser binary:

```powershell
cargo build --release -p madify
```

### Choosing the target OS

One repository, two build targets. Pick the OS with a flag; the output lands in `dist\`.

```powershell
.\build.ps1                 # native Windows build (default)
.\build.ps1 -Target linux   # cross-build ELF via ./build.sh linux (needs rustup musl target)
```

```bash
./build.sh            # target = the OS you are on
./build.sh windows    # Madify.exe + Madify-Setup.exe into dist/
./build.sh linux      # madify-linux (ELF) into dist/
./build.sh linux -t   # run the tests first, then build
```

Cross-building needs the rustup target:

```bash
rustup target add x86_64-unknown-linux-musl   # from Windows: no GNU linker needed (uses rust-lld)
rustup target add x86_64-unknown-linux-gnu    # from Linux: needs the GNU toolchain
rustup target add x86_64-pc-windows-msvc
```

The Windows-only crates (`windows`, `webview2-com`) are gated behind
`[target.'cfg(windows)'.dependencies]`, so a non-Windows target never pulls them in.
`build.rs` plants the `.exe` icon only when `CARGO_CFG_TARGET_OS` is `windows`.

### Running on Linux

The Linux build has no extra crates: it loads the system GTK 3 and WebKitGTK 4.1 at run time.

```bash
sudo apt install libgtk-3-0 libwebkit2gtk-4.1-0   # Debian/Ubuntu
./build.sh linux && ./dist/madify-linux
```

Build on Linux (GNU target) for a working window. The static musl ELF made from Windows
compiles and runs the tests, but cannot load GTK, so it cannot open the browser.

Not available with WebKitGTK: Chrome extensions, pausing downloads, DNS over HTTPS, the
blocked-request counter, and picture-in-picture. Madify hides those controls on Linux.

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | The browser: window, tabs, UI drawing, settings, home page, extensions |
| `src/engine/` | Web engine dispatcher; WebView2 backend on Windows, placeholder elsewhere |
| `src/services/` | Extensions (CRX3), Google sign-in, downloads, clipboard, shell integration |
| `src/plat/` | Platform-neutral geometry/types and the non-Windows Win32 compatibility layer |
| `setup/` | The installer and uninstaller (one self-drawn exe) |
| `assets/` | Icon, logo, and `lang.txt` (the four-language string table) |
| `store/` | Microsoft Store packaging |
| `build.ps1` | Builds the browser and the installer into `dist\` |
| `build.sh` | Builds either target (`windows`/`linux`) into `dist/` |

Interface strings are keyed in Indonesian in the code and translated in `assets/lang.txt` as `id|en|es|zh`. The tests check that every key is present in all four languages.

## Contributing

Contributions are welcome — bug fixes, features, translations, and documentation.

1. Open an [issue](https://github.com/madriztra/Madify/issues) first for anything larger than a small fix, so we can agree on the approach.
2. Fork, create a branch, and make your change. Keep it focused.
3. Run `.\build.ps1 -Test` and make sure the tests pass.
4. Open a pull request describing what changed and why.

Please keep the code style consistent with what is already there. By contributing you agree that your contribution is licensed under the project's MIT license.

## Google sign-in (optional)

Google sign-in needs a `google.json` OAuth client file from Google Cloud. It is read at build time (and at runtime from beside `Madify.exe` or the data folder) and is intentionally **git-ignored** — it is never committed. The browser builds and runs fine without it; Google sign-in is simply disabled.

## CLI control (automation)

Madify can be driven from a script, which is how the end-to-end tests work. Start the browser with `--ipc` — the bridge stays off otherwise — then send it commands from another process:

```powershell
.\Madify.exe --ipc
.\Madify.exe --cli get
.\Madify.exe --cli cmd new_tab
.\Madify.exe --cli type "kucing lucu"
.\Madify.exe --cli enter
```
Every command prints one JSON object, `{"ok":true,...}` or `{"ok":false,"error":"..."}`, and exits non-zero on failure. `get` returns the whole window state: `url`, `title`, `page`, `edit`, `tabs`, `active`, `loading`, `user_full`, content and client rects, `dpi`.

- `get` — print the window state
- `cmd <name>` — run a browser command (`new_tab`, `fullscreen`, `reload`, `tab <n>`, …)
- `go <url>` / `nav <url>` — go to a URL in the active tab
- `type <text>` / `enter` / `key <F11> [--ctrl]` — address bar and keyboard
- `click <x> <y> [button]` / `wheel <delta>` — mouse, in content coordinates
- `eval <js>` — run JavaScript in the active page
- `script <file.json>` — run a list of steps (below)

`--timeout <ms>` sets how long to wait for a reply (default 15 s). Exit code 2 means Madify is not running, 3 means it did not answer.

A script is a JSON array. Each step may act (`do`/`op`), wait, and assert a key against a literal value (`is`) or against another key of the same reply (`eq`):
```json
[
  { "do": "cmd", "args": ["unfull"], "wait": 300 },
  { "do": "cmd", "args": ["fullscreen"], "wait": 300 },
  { "assert": "content", "eq": "client" },
  { "do": "type", "args": ["madify cli"], "assert": "edit", "is": "madify cli" },
  { "do": "enter", "wait_url": "google" },
  { "assert": "page", "is": "web" }
]
```
`wait` is a pause after the action and `wait_url` waits until the URL contains that text. A step with only `assert` reads the current state. The script stops at the first failure and exits 1. Assertions on `edit` must sit on the `type` step: the address bar is cleared before the next step sees it.

## License

[MIT](LICENSE) © 2026 madriztra.

Madify renders pages with Microsoft WebView2, which is made by Microsoft and governed by Microsoft's own terms.
