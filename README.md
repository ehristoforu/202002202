# Zolt

A lightweight, memory-conscious desktop browser for Windows 11 and Linux
(Mint, Ubuntu 22.04+). The production engine is the system webview: WebView2
on Windows, WebKitGTK 4.1 on Linux. An optional original C++ engine is a later
milestone and never blocks the system-engine build.

Status: **M1 — minimal browser**. One window, a trusted UI webview, one content
webview, address bar and back/forward/reload. Multiple tabs arrive in M2.

## Rules that shape the code

- Rust is the application language. C/C++ only where it buys something real.
- One source of truth for tabs, navigation, settings, permissions and profiles.
- One Tao window per application window; one trusted UI webview; one child
  webview per live tab.
- Website content is untrusted. Only the UI webview receives privileged IPC.
- Memory is an architectural constraint, not a cleanup task: tab sleeping,
  a live-tab cap and lazy restore come before feature breadth.
- Keep the workspace small. Crates are added when their milestone starts, not
  before.

## Layout

```text
crates/core     pure logic: address resolution, viewport geometry, tab policy
crates/app      entry point, event loop, window, platform glue
ui/             trusted browser UI assets (M1)
docs/           architecture and reference notes
tests/          integration and compatibility tests
examples/       local reference checkouts, ignored by Git
```

`storage`, `adblock`, `extensions` and `engine` crates are introduced by the
milestone that needs them. `native/zolt-engine` is introduced in M9.

## Building

Local compilation is forbidden for this project. GitHub Actions is the only
build and test environment. Push a branch and inspect the CI run.

Local work is limited to editing, reading, searching, formatting and Git.

## Linux packages

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev build-essential pkg-config
```

## Milestones

M0 infrastructure → M1 minimal browser → M2 browser core → M3 memory →
M4 privacy/adblock → M5 browser tools → M6 media → M7 extensions →
M8 advanced UI → M9 C++ engine → M10 distribution.

Every milestone stops for review with CI links and honest unverified items.

## License

MIT. Reference projects under `examples/` keep their own licenses; see
`docs/reference-notes.md`. No reference code has been copied.
