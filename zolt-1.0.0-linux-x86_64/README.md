# Zolt

A lightweight, memory-conscious desktop browser for Windows 11 and Linux
(Mint, Ubuntu 22.04+). The production engine is the system webview: WebView2
on Windows, WebKitGTK 4.1 on Linux. An optional original C++ engine is a later
milestone and never blocks the system-engine build.

Status: **M10 — distribution**. Tabs, sleeping, history, bookmarks, downloads,
find, zoom, settings, themes, tracker hygiene, media guards and user scripts
work on the system webview. A native C++ engine skeleton builds in CI; the
system webview remains the production engine.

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
- Sleeping tabs: idle background tabs and tabs above the live cap release
  their webviews and reload on activation.
- Session restore of open tabs and the active tab.
- JSON settings (`settings.json`) with a settings panel and light/dark/system
  themes.
- SQLite history and bookmarks (`zolt.db`), bookmarks star and panels.
- Address bar, search fallback, back/forward/reload.
- Find in page, per-tab zoom, downloads with a downloads panel.
- Tracker host blocking, tracking-parameter cleanup, DNT/Sec-GPC headers.
- Autoplay guard and per-tab mute.
- User scripts: `*.js` files in `<profile>/extensions`.
- History records committed http(s) pages; downloads go to
  `<profile>/downloads`.

## Layout

```text
crates/core     pure logic: address, navigation, geometry, tab model, memory
crates/engine   Tao/Wry platform surface (Windows child webviews, GTK Fixed)
crates/storage  profile JSON, settings, session, SQLite history/bookmarks
crates/adblock  tracker domains and tracking-parameter cleanup
crates/app      entry point, event loop, window, IPC, UI wiring
ui/             trusted browser UI assets
native/         optional C++ Zolt Engine skeleton (CMake, not the default engine)
packaging/      Linux desktop entry, icon and install script
docs/           architecture and reference notes
tests/          integration and compatibility tests
examples/       local reference checkouts, ignored by Git
```

The native engine is a static library with a C ABI, built and smoke-tested in
CI. It is not linked into the browser yet; the system webview remains the only
production engine.

## Profile data

| Platform | Default directory |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/zolt` or `~/.config/zolt` |
| Windows | `%LOCALAPPDATA%\Zolt` |

Set `ZOLT_PROFILE_DIR` for portable mode. Files:

- `settings.json` — search engine, theme, restore session, live-tab limit,
  sleep timeout, tracker/privacy toggles, autoplay and user scripts.
- `session.json` — open tab URLs, titles, mute state and active tab.
- `zolt.db` — SQLite history and bookmarks, WAL mode.
- `downloads/` — downloaded files, unique names.
- `extensions/` — optional `*.js` user scripts loaded into new tabs.

## Building

Local compilation is forbidden for this project. GitHub Actions is the only
build and test environment. Push a branch and inspect the CI run.

Local work is limited to editing, reading, searching, formatting and Git.

## Linux packages

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev build-essential pkg-config
```

## Linux package

The release tarball contains `zolt`, `zolt.desktop`, `zolt.svg` and
`install.sh`:

```sh
tar -xzf zolt-1.0.0-linux-x86_64.tar.gz
cd zolt-1.0.0-linux-x86_64
./install.sh
```

`PREFIX=/usr/local ./install.sh` installs system-wide. The binary needs the
GTK 3 and WebKitGTK 4.1 runtime packages listed above.

## Milestones

M0 infrastructure → M1 minimal browser → M2 browser core → M3 memory →
M4 privacy/adblock → M5 browser tools → M6 media → M7 user scripts →
M8 advanced UI → M9 C++ engine skeleton → M10 distribution.

Remaining known gaps are listed in the release notes: subresource ad blocking,
true WebExtensions, permission prompts, and linking the native engine.

## License

MIT. Reference projects under `examples/` keep their own licenses; see
`docs/reference-notes.md`. No reference code has been copied.
