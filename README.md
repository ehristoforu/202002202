# Zolt

A lightweight, memory-conscious desktop browser for Windows 11 and Linux
(Mint, Ubuntu 22.04+). The production engine is the system webview: WebView2
on Windows, WebKitGTK 4.1 on Linux. An optional original C++ engine is a later
milestone and never blocks the system-engine build.

Status: **M2 — browser core**. Multiple tabs, per-tab webviews, session restore,
JSON settings, SQLite history and bookmarks. Tab sleeping and the live-tab cap
arrive in M3.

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

## What works

- Multiple tabs, per-tab webviews, tab strip, new/close/activate.
- Session restore of open tabs and the active tab.
- JSON settings (`settings.json`): search engine and session restore.
- SQLite history and bookmarks (`zolt.db`).
- Address bar, search fallback, back/forward/reload, bookmarks star.
- Bookmarks and history panels. History records committed http(s) pages.

## Layout

```text
crates/core     pure logic: address, navigation, geometry, tab model, session
crates/engine   Tao/Wry platform surface (Windows child webviews, GTK Fixed)
crates/storage  profile JSON, settings, session, SQLite history/bookmarks
crates/app      entry point, event loop, window, IPC, UI wiring
ui/             trusted browser UI assets
docs/           architecture and reference notes
tests/          integration and compatibility tests
examples/       local reference checkouts, ignored by Git
```

`adblock` and `extensions` crates are introduced by their milestones.
`native/zolt-engine` is introduced in M9.

## Profile data

| Platform | Default directory |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/zolt` or `~/.config/zolt` |
| Windows | `%LOCALAPPDATA%\Zolt` |

Set `ZOLT_PROFILE_DIR` for portable mode. Files:

- `settings.json` — search engine (`duckDuckGo`, `google`, `bing`, `brave`) and
  `restoreSession`.
- `session.json` — open tab URLs, titles and active tab.
- `zolt.db` — SQLite history and bookmarks, WAL mode.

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
