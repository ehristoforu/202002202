# Reference notes

Date: 2026-12-02. Sources are the local checkouts under `examples/` (ignored by
Git). This file records what was studied, the license position, and what may be
reused. No code has been copied into Zolt.

## License position

| Reference | License | Reuse |
| --- | --- | --- |
| Ladybird | BSD-2-Clause | Concepts; attribution required if code is ever copied |
| SerenityOS | BSD-2-Clause | Concepts; attribution required if code is ever copied |
| WebKit | per-file BSD-2 / LGPL-2.1 | Concepts only; verify each file before any reuse |
| NetSurf | GPL-2.0 | Study only; incompatible with MIT source reuse |
| litehtml | BSD-3-Clause | Concepts; attribution required if copied |
| CEF | BSD-3-Clause | Embedding concepts only |
| QuickJS-NG | MIT | Candidate embedded JS engine for Zolt Engine |
| Servo | MPL-2.0 | Architecture study; file-level copyleft |
| Decentraleyes | MPL-2.0 | Filtering concepts, study only |
| Privacy Badger | GPL-3.0 | Study only |
| volt-browser | no license, all rights reserved | Study only |
| browser-rust | no license file | Study only |
| pluma | no license file | Study only |
| yas-browser, mare-browser, axiom, Taser-Browser, browser | MIT | Concepts; attribution if copied |

`browser-rust` documents a Tao/Wry multi-webview layout and WebView2 request
interception. `volt-browser` documents WebView2 suspension thresholds and
memory trade-offs. Neither is licensed for reuse, so only the public API
knowledge and measured conclusions were used.

## Findings that affect Zolt

### Window and webview composition

- Wry 0.58.2 `build_as_child` creates a child webview on Windows, macOS and
  X11. It explicitly does not work on Wayland.
- On Linux the portable path is `WebViewBuilderExtUnix::build_gtk` with a
  `gtk::Fixed` packed into `window.default_vbox()`. Bounds are set per webview.
  This works under X11 and Wayland because GTK owns the surface.
- Tao 0.38 exposes `gtk_window()`, `default_vbox()` and GTK 0.19 types.
- One window with multiple child webviews is the right model. Separate OS
  windows per tab add compositor and focus problems for no memory gain.

### Memory

- Destroying the webview is the only reliable way to release renderer memory.
  Hiding a webview keeps its process and document alive.
- WebView2 exposes `TrySuspend` and `MemoryUsageTargetLevel`; Wry does not
  expose them cross-platform. Native COM hooks are a Windows-only M3 task.
- WebKitGTK shares a `WebKitWebContext`; all normal tabs must use one context,
  with separate contexts only for private profiles.
- Volt's measurements show the dominant cost is renderer processes, not the
  Rust UI process. The live-tab cap is therefore the main lever.
- Do not mix suspension and low-memory-target calls; WebView2 documents that
  target changes are ignored during suspension.
- Do not promise exact per-tab memory. Report measured process groups and mark
  estimates as estimates.

### Engine work

- Ladybird and Serenity show a clean split between DOM/style/layout and the
  embedding application, with a narrow IPC surface.
- litehtml is a compact HTML/CSS layout library, but it is not a browser
  engine and has no scripting or security model.
- QuickJS-NG is MIT, small and embeddable. It is the leading candidate for the
  Zolt Engine JavaScript runtime; no JS engine will be written from scratch.
- The C++ engine must stay independently buildable and expose only opaque
  handles plus explicit ownership across a C ABI.

### Filtering

- Brave's `adblock` crate (0.13.6) provides matching and cosmetic resources.
- WebView2 request interception and WebKitGTK content blockers are different
  mechanisms. The adblock crate is the shared rule source, not a shared
  enforcement path.
- WebKit content-blocker JSON cannot express every ABP rule. Unsupported
  categories must be documented, not silently dropped.

## Decisions recorded for M0

- Workspace starts with `zolt-core` and `zolt-app` only.
- TLS and HTTP are delegated to the system webview; Zolt adds no network stack.
- Default search is DuckDuckGo until settings exist.
- Address-bar input rejects `javascript:`, `data:` and `file:` schemes.
- No C++ skeleton until M9, to avoid empty build targets.
