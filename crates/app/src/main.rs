#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod ipc;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use tao::{
    dpi::{LogicalSize, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, Icon, Window, WindowBuilder},
};
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionResponse, Rect, WebContext, WebView,
    WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize as WryLogicalSize},
    http::{HeaderMap, HeaderValue, Request},
};
use zolt_core::{
    address::{AddressTarget, SearchEngine, resolve_address, search_url},
    layout::{Rect as LayoutRect, chrome_rect, content_rect},
    memory::{LiveTab, tabs_to_sleep},
    navigation::{display_url, is_allowed_content_url, is_trusted_ui_url},
    tab::{TabId, Tabs},
};
use zolt_engine::Surface;
use zolt_storage::{Bookmark, HistoryEntry, Language, Profile, Settings, Storage, SuggestEntry};

use ipc::{IpcCommand, PanelKind};

const INITIAL_WIDTH: f64 = 1280.0;
const INITIAL_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 640.0;
const MIN_HEIGHT: f64 = 480.0;
const UI_URL: &str = "zolt://localhost/";
const MAX_IPC_BYTES: usize = 8 * 1024;
const MAX_ADDRESS_BYTES: usize = 4 * 1024;
const MAX_SESSION_TABS: usize = 50;
const TICK_INTERVAL: Duration = Duration::from_secs(15);
const FINDBAR_HEIGHT: f64 = 40.0;

#[derive(Debug)]
enum UserEvent {
    Ipc(IpcCommand),
    UiLoaded,
    UrlChanged {
        tab: TabId,
        url: String,
    },
    TitleChanged {
        tab: TabId,
        title: String,
    },
    LoadStarted {
        tab: TabId,
    },
    LoadFinished {
        tab: TabId,
    },
    Action(String),
    BlockedTracker,
    OpenInNewTab {
        url: String,
        private: bool,
    },
    DownloadStarted {
        url: String,
        path: Option<PathBuf>,
    },
    DownloadFinished {
        url: String,
        path: Option<PathBuf>,
        ok: bool,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SiteInfo {
    url: String,
    secure: bool,
    private: bool,
    zoom: f64,
    live_tabs: usize,
    memory_mb: u64,
    engine: &'static str,
    blocked: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadView {
    url: String,
    path: Option<String>,
    done: bool,
    ok: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TabView {
    id: TabId,
    title: String,
    url: String,
    loading: bool,
    sleeping: bool,
    zoom: f64,
    muted: bool,
    pinned: bool,
    private: bool,
    split: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct UiState {
    url: String,
    title: String,
    loading: bool,
    can_go_back: bool,
    can_go_forward: bool,
    bookmarked: bool,
    panel: Option<PanelKind>,
    tabs: Vec<TabView>,
    active_id: Option<TabId>,
    live_tabs: usize,
    memory_mb: u64,
    theme: &'static str,
    language: &'static str,
    fullscreen: bool,
    private: bool,
    split: Option<TabId>,
}

struct Browser {
    // Webviews drop before the surface and contexts that own their platform
    // backing.
    ui: WebView,
    views: HashMap<TabId, WebView>,
    #[allow(dead_code)] // Keeps the GTK container alive for the webviews.
    surface: Surface,
    #[allow(dead_code)] // Keeps the UI web context alive for the webview.
    ui_context: WebContext,
    #[allow(dead_code)] // Keeps the content web context alive for the webviews.
    content_context: WebContext,
    window: Window,
    proxy: EventLoopProxy<UserEvent>,
    tabs: Tabs,
    profile: Profile,
    storage: Option<Storage>,
    panel: Option<PanelKind>,
    ui_ready: bool,
    find_open: bool,
    last_used: HashMap<TabId, Instant>,
    zooms: HashMap<TabId, f64>,
    downloads: Vec<DownloadView>,
    user_scripts: Vec<String>,
    closed: Vec<(String, String)>,
    fullscreen: bool,
    split: Option<TabId>,
    blocked: usize,
    last_action: Instant,
}

impl Browser {
    fn new(window: Window, proxy: EventLoopProxy<UserEvent>) -> Result<Self, SurfaceError> {
        let profile = Profile::open();
        let user_scripts = if profile.settings.user_scripts {
            profile.user_scripts()
        } else {
            Vec::new()
        };
        let storage = profile
            .db_path()
            .and_then(|path| match Storage::open(&path) {
                Ok(storage) => Some(storage),
                Err(error) => {
                    eprintln!("zolt: history and bookmarks unavailable: {error}");
                    None
                }
            });
        let surface = Surface::new(&window)?;
        let mut ui_context = WebContext::new(None);
        let content_context = WebContext::new(None);
        let (ui_bounds, _) = bounds(&window);

        let ui_ipc_proxy = proxy.clone();
        let ui_load_proxy = proxy.clone();
        let ui = surface.build(
            &window,
            WebViewBuilder::new_with_web_context(&mut ui_context)
                .with_bounds(ui_bounds)
                .with_custom_protocol("zolt".to_owned(), |_id, request| assets::handle(request))
                .with_url(UI_URL)
                .with_ipc_handler(move |request: Request<String>| {
                    if request.body().len() > MAX_IPC_BYTES {
                        return;
                    }
                    if let Ok(command) = serde_json::from_str::<IpcCommand>(request.body()) {
                        let _ = ui_ipc_proxy.send_event(UserEvent::Ipc(command));
                    }
                })
                .with_navigation_handler(|url| is_trusted_ui_url(&url))
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .with_on_page_load_handler(move |event, _| {
                    if matches!(event, PageLoadEvent::Finished) {
                        let _ = ui_load_proxy.send_event(UserEvent::UiLoaded);
                    }
                }),
        )?;

        let mut browser = Self {
            ui,
            views: HashMap::new(),
            surface,
            ui_context,
            content_context,
            window,
            proxy,
            tabs: Tabs::new(),
            profile,
            storage,
            panel: None,
            ui_ready: false,
            find_open: false,
            last_used: HashMap::new(),
            zooms: HashMap::new(),
            downloads: Vec::new(),
            user_scripts,
            closed: Vec::new(),
            fullscreen: false,
            split: None,
            blocked: 0,
            last_action: Instant::now(),
        };

        let mut session = if browser.profile.settings.restore_session {
            browser.profile.load_session()
        } else {
            None
        };

        if let Some(session) = session.as_mut() {
            session.tabs.truncate(MAX_SESSION_TABS);
        }

        if let Some(session) = session {
            browser.zooms = session
                .tabs
                .iter()
                .map(|tab| (tab.id, tab.zoom.clamp(0.5, 2.0)))
                .collect();
            browser.tabs = Tabs::restore(session);
            let items: Vec<(TabId, String)> = browser
                .tabs
                .iter()
                .map(|tab| (tab.id, tab.url.clone()))
                .collect();

            // Only the active tab gets a webview at startup. The rest restore
            // lazily when activated.
            for (id, url) in items {
                if browser.tabs.active() != Some(id) {
                    continue;
                }
                if let Err(error) = browser.create_view(id, &url) {
                    eprintln!("zolt: failed to restore tab {id}: {error}");
                    browser.tabs.close(id);
                }
            }
        }

        if browser.tabs.is_empty() {
            browser.open_tab();
        } else {
            browser.show_active();
        }

        if let Some(arg) = std::env::args().skip(1).find(|arg| !arg.starts_with('-')) {
            browser.open_tab();
            browser.navigate(&arg);
        }

        browser.update_window_title();
        Ok(browser)
    }

    fn create_view(&mut self, id: TabId, url: &str) -> Result<(), SurfaceError> {
        let (_, content_bounds) = bounds(&self.window);
        let url = if self.profile.settings.strip_tracking_params {
            zolt_adblock::strip_tracking_params(url)
        } else {
            url.to_owned()
        };
        let block_trackers = self.profile.settings.block_trackers;
        let block_autoplay = self.profile.settings.block_autoplay;
        let muted = self.tabs.get(id).is_some_and(|tab| tab.muted);
        let private = self.tabs.get(id).is_some_and(|tab| tab.private);
        let top_sites = self.top_sites();
        let user_scripts = if self.profile.settings.user_scripts {
            self.user_scripts.clone()
        } else {
            Vec::new()
        };

        let nav_proxy = self.proxy.clone();
        let title_proxy = self.proxy.clone();
        let load_proxy = self.proxy.clone();
        let action_proxy = self.proxy.clone();
        let window_proxy = self.proxy.clone();
        let blocked_proxy = self.proxy.clone();

        let builder = WebViewBuilder::new_with_web_context(&mut self.content_context)
            .with_bounds(content_bounds)
            .with_visible(false)
            .with_incognito(private)
            .with_back_forward_navigation_gestures(true)
            .with_hotkeys_zoom(true)
            .with_devtools(true)
            .with_navigation_handler(move |url| {
                if let Some(action) = url.strip_prefix("zolt-action:") {
                    let action = action.split('?').next().unwrap_or_default().to_owned();
                    let _ = action_proxy.send_event(UserEvent::Action(action));
                    return false;
                }
                if !is_allowed_content_url(&url) {
                    return false;
                }
                if block_trackers && zolt_adblock::is_tracker(&url) {
                    eprintln!("zolt: blocked tracker {url}");
                    let _ = blocked_proxy.send_event(UserEvent::BlockedTracker);
                    return false;
                }
                let _ = nav_proxy.send_event(UserEvent::UrlChanged { tab: id, url });
                true
            })
            .with_document_title_changed_handler(move |title| {
                let _ = title_proxy.send_event(UserEvent::TitleChanged { tab: id, title });
            })
            .with_on_page_load_handler(move |event, _| {
                let event = match event {
                    PageLoadEvent::Started => UserEvent::LoadStarted { tab: id },
                    PageLoadEvent::Finished => UserEvent::LoadFinished { tab: id },
                };
                let _ = load_proxy.send_event(event);
            })
            .with_new_window_req_handler(move |url, _| {
                if is_allowed_content_url(&url) {
                    let _ = window_proxy.send_event(UserEvent::OpenInNewTab { url, private });
                }
                NewWindowResponse::Deny
            })
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_initialization_script(media_script(block_autoplay, muted))
            .with_initialization_script(shortcut_script())
            .with_initialization_script(reader_script())
            .with_initialization_script(cosmetic_script(block_trackers));

        let builder = user_scripts.into_iter().fold(builder, |builder, script| {
            builder.with_initialization_script(script)
        });

        let download_dir = self.profile.download_dir();
        let started_proxy = self.proxy.clone();
        let finished_proxy = self.proxy.clone();
        let builder = builder
            .with_download_started_handler(move |url, path| {
                let Some(dir) = &download_dir else {
                    let _ =
                        started_proxy.send_event(UserEvent::DownloadStarted { url, path: None });
                    return true;
                };
                let target = unique_path(&dir.join(file_name(&url)));
                *path = target.clone();
                let _ = started_proxy.send_event(UserEvent::DownloadStarted {
                    url,
                    path: Some(target),
                });
                true
            })
            .with_download_completed_handler(move |url, path, ok| {
                let _ = finished_proxy.send_event(UserEvent::DownloadFinished { url, path, ok });
            });

        let builder = if url.is_empty() {
            builder.with_html(start_page(
                self.profile.settings.search_engine,
                self.profile.settings.language,
                &top_sites,
            ))
        } else {
            builder.with_url(&url)
        };

        let view = self.surface.build(&self.window, builder)?;
        let zoom = self.zooms.get(&id).copied().unwrap_or(1.0);
        if (zoom - 1.0).abs() > f64::EPSILON {
            let _ = view.zoom(zoom);
        }
        self.views.insert(id, view);
        self.last_used.insert(id, Instant::now());
        Ok(())
    }

    /// Recreate a sleeping tab's webview and load its last URL.
    fn wake_tab(&mut self, id: TabId) {
        if self.views.contains_key(&id) {
            return;
        }
        let Some(url) = self.tabs.get(id).map(|tab| tab.url.clone()) else {
            return;
        };
        if let Err(error) = self.create_view(id, &url) {
            eprintln!("zolt: failed to wake tab {id}: {error}");
            return;
        }
        if let Some(meta) = self.tabs.get_mut(id) {
            meta.loading = true;
        }
    }

    fn sleep_tab(&mut self, id: TabId) {
        if self.tabs.active() == Some(id) || self.split == Some(id) {
            return;
        }
        if self.views.remove(&id).is_some() {
            if let Some(meta) = self.tabs.get_mut(id) {
                meta.loading = false;
            }
            self.last_used.remove(&id);
        }
    }

    fn live_tabs(&self) -> Vec<LiveTab> {
        self.last_used
            .iter()
            .filter(|(id, _)| self.views.contains_key(id))
            .map(|(id, last_active)| LiveTab {
                id: *id,
                last_active: *last_active,
            })
            .collect()
    }

    /// Sleep least-recently-used background tabs above the live cap.
    fn enforce_cap(&mut self) {
        let live = self.live_tabs();
        let sleeping = tabs_to_sleep(
            &live,
            self.tabs.active(),
            self.profile.settings.live_tab_cap(),
            Duration::ZERO,
            Instant::now(),
        );
        for id in sleeping {
            self.sleep_tab(id);
        }
    }

    /// Periodic pass: sleep background tabs idle past the configured timeout.
    fn tick(&mut self) {
        let live = self.live_tabs();
        let sleeping = tabs_to_sleep(
            &live,
            self.tabs.active(),
            self.profile.settings.live_tab_cap(),
            self.profile.settings.idle_timeout(),
            Instant::now(),
        );
        if sleeping.is_empty() {
            return;
        }
        for id in sleeping {
            self.sleep_tab(id);
        }
        self.push_state();
    }

    fn handle(&mut self, event: UserEvent) {
        match event {
            UserEvent::Ipc(command) => self.handle_command(command),
            UserEvent::UiLoaded => {
                if !self.ui_ready {
                    eprintln!("zolt: ui ready");
                }
                self.ui_ready = true;
                self.push_state();
            }
            UserEvent::UrlChanged { tab, url } => {
                if let Some(url) = display_url(&url)
                    && let Some(meta) = self.tabs.get_mut(tab)
                {
                    meta.url = url.to_owned();
                }
                self.push_state();
            }
            UserEvent::TitleChanged { tab, title } => {
                let title = title.trim();
                if let Some(meta) = self.tabs.get_mut(tab) {
                    meta.title = if title.is_empty() {
                        "New Tab".to_owned()
                    } else {
                        title.to_owned()
                    };
                }
                if self.tabs.active() == Some(tab) {
                    self.update_window_title();
                }
                self.push_state();
            }
            UserEvent::LoadStarted { tab } => {
                if let Some(meta) = self.tabs.get_mut(tab) {
                    meta.loading = true;
                }
                self.push_state();
            }
            UserEvent::LoadFinished { tab } => {
                eprintln!("zolt: page loaded");
                self.refresh_tab(tab);
                if let Some(meta) = self.tabs.get_mut(tab) {
                    meta.loading = false;
                }
                self.record_visit(tab);
                self.update_window_title();
                self.push_state();
                self.save_session();
            }
            UserEvent::Action(action) => self.handle_action(&action),
            UserEvent::BlockedTracker => {
                self.blocked = self.blocked.saturating_add(1);
                self.push_state();
            }
            UserEvent::OpenInNewTab { url, private } => {
                let url = if self.profile.settings.strip_tracking_params {
                    zolt_adblock::strip_tracking_params(&url)
                } else {
                    url
                };
                self.open_tab_with(&url, "New Tab", private);
            }
            UserEvent::DownloadStarted { url, path } => {
                self.downloads.push(DownloadView {
                    url,
                    path: path.map(|path| path.display().to_string()),
                    done: false,
                    ok: false,
                });
                if self.panel == Some(PanelKind::Downloads) {
                    self.push_downloads();
                }
            }
            UserEvent::DownloadFinished { url, path, ok } => {
                let path = path.map(|path| path.display().to_string());
                if let Some(download) = self
                    .downloads
                    .iter_mut()
                    .rev()
                    .find(|download| download.url == url && !download.done)
                {
                    download.done = true;
                    download.ok = ok;
                    if path.is_some() {
                        download.path = path;
                    }
                }
                if self.panel == Some(PanelKind::Downloads) {
                    self.push_downloads();
                }
                self.push_call("toast", &if ok { "saved" } else { "failed" });
            }
        }
    }

    fn handle_command(&mut self, command: IpcCommand) {
        match command {
            IpcCommand::Navigate { input } => self.navigate(&input),
            IpcCommand::Back => self.go_back(),
            IpcCommand::Forward => self.go_forward(),
            IpcCommand::Reload => self.reload(),
            IpcCommand::NewTab => self.open_tab(),
            IpcCommand::NewPrivateTab => self.open_private_tab(),
            IpcCommand::CloseTab { id } => self.close_tab(id),
            IpcCommand::ActivateTab { id } => self.activate_tab(id),
            IpcCommand::ShowPanel { kind } => self.open_panel(kind),
            IpcCommand::ClosePanel => self.close_panel(),
            IpcCommand::ToggleBookmark => self.toggle_bookmark(),
            IpcCommand::RemoveBookmark { url } => self.remove_bookmark(&url),
            IpcCommand::ClearHistory => self.clear_history(),
            IpcCommand::OpenUrl { url } => self.open_url(&url),
            IpcCommand::ZoomIn => self.zoom_by(0.1),
            IpcCommand::ZoomOut => self.zoom_by(-0.1),
            IpcCommand::ZoomReset => self.set_zoom(1.0),
            IpcCommand::Find {
                query,
                forward,
                first,
            } => self.find(&query, forward, first),
            IpcCommand::OpenFind => self.open_find(),
            IpcCommand::CloseFind => self.close_find(),
            IpcCommand::ClearDownloads => {
                self.downloads.clear();
                if self.panel == Some(PanelKind::Downloads) {
                    self.push_downloads();
                }
            }
            IpcCommand::ToggleMute => self.toggle_mute(),
            IpcCommand::UpdateSettings { settings } => self.update_settings(settings),
            IpcCommand::ReopenTab => self.reopen_tab(),
            IpcCommand::NextTab => self.cycle_tab(1),
            IpcCommand::PrevTab => self.cycle_tab(-1),
            IpcCommand::ActivateIndex { index } => self.activate_index(index),
            IpcCommand::ToggleFullscreen => self.toggle_fullscreen(),
            IpcCommand::Print => self.print_page(),
            IpcCommand::DevTools => self.open_devtools(),
            IpcCommand::ToggleReader => self.toggle_reader(),
            IpcCommand::TogglePin { id } => self.toggle_pin(id),
            IpcCommand::DuplicateTab => self.duplicate_tab(),
            IpcCommand::MoveTab { id, index } => {
                if self.tabs.move_to(id, index) {
                    self.push_state();
                    self.save_session();
                }
            }
            IpcCommand::ToggleSplit => self.toggle_split(),
            IpcCommand::OpenDownload { path, folder } => self.open_download(&path, folder),
            IpcCommand::ImportBookmarks => self.import_bookmarks(),
            IpcCommand::UnlockCopy => self.unlock_copy(),
            IpcCommand::ClearSiteData => self.clear_site_data(),
            IpcCommand::Suggest { query } => self.suggest(&query),
            IpcCommand::UiReady => eprintln!("zolt: ui script ready"),
            IpcCommand::UiError { message } => {
                let message: String = message.chars().take(512).collect();
                eprintln!("zolt: ui error: {message}");
            }
        }
    }

    fn handle_action(&mut self, action: &str) {
        let now = Instant::now();
        if now.saturating_duration_since(self.last_action) < Duration::from_millis(60) {
            return;
        }
        self.last_action = now;

        match action {
            "back" => self.go_back(),
            "forward" => self.go_forward(),
            "reload" => self.reload(),
            "newTab" => self.open_tab(),
            "newPrivateTab" => self.open_private_tab(),
            "closeTab" => {
                if let Some(id) = self.tabs.active() {
                    self.close_tab(id);
                }
            }
            "reopenTab" => self.reopen_tab(),
            "nextTab" => self.cycle_tab(1),
            "prevTab" => self.cycle_tab(-1),
            "activateIndex1" => self.activate_index(1),
            "activateIndex2" => self.activate_index(2),
            "activateIndex3" => self.activate_index(3),
            "activateIndex4" => self.activate_index(4),
            "activateIndex5" => self.activate_index(5),
            "activateIndex6" => self.activate_index(6),
            "activateIndex7" => self.activate_index(7),
            "activateIndex8" => self.activate_index(8),
            "activateLast" => self.activate_index(usize::MAX),
            "focusAddress" => self.focus_address(),
            "find" => self.open_find(),
            "bookmarks" => self.open_panel(PanelKind::Bookmarks),
            "history" => self.open_panel(PanelKind::History),
            "downloads" => self.open_panel(PanelKind::Downloads),
            "settings" => self.open_panel(PanelKind::Settings),
            "site" => self.open_panel(PanelKind::Site),
            "split" => self.toggle_split(),
            "importBookmarks" => self.import_bookmarks(),
            "unlockCopy" => self.unlock_copy(),
            "clearSiteData" => self.clear_site_data(),
            "toggleBookmark" => self.toggle_bookmark(),
            "zoomIn" => self.zoom_by(0.1),
            "zoomOut" => self.zoom_by(-0.1),
            "zoomReset" => self.set_zoom(1.0),
            "toggleMute" => self.toggle_mute(),
            "reader" => self.toggle_reader(),
            "fullscreen" => self.toggle_fullscreen(),
            "print" => self.print_page(),
            "devtools" => self.open_devtools(),
            _ => {}
        }
    }

    fn open_find(&mut self) {
        if self.fullscreen {
            return;
        }
        if !self.find_open {
            self.find_open = true;
            self.apply_bounds();
        }
        let _ = self.ui.focus();
        self.push_call("focusFind", &());
    }

    fn close_find(&mut self) {
        if self.find_open {
            self.find_open = false;
            self.apply_bounds();
        }
    }

    fn focus_address(&self) {
        let _ = self.ui.focus();
        self.push_call("focusAddress", &());
    }

    fn cycle_tab(&mut self, delta: isize) {
        let ids = self.tabs.ids();
        if ids.len() < 2 {
            return;
        }
        let position = ids
            .iter()
            .position(|id| Some(*id) == self.tabs.active())
            .unwrap_or(0) as isize;
        let next = (position + delta).rem_euclid(ids.len() as isize) as usize;
        self.activate_tab(ids[next]);
    }

    fn activate_index(&mut self, index: usize) {
        let ids = self.tabs.ids();
        if ids.is_empty() {
            return;
        }
        let position = if index == usize::MAX {
            ids.len() - 1
        } else {
            index.saturating_sub(1).min(ids.len() - 1)
        };
        self.activate_tab(ids[position]);
    }

    fn reopen_tab(&mut self) {
        let Some((url, title)) = self.closed.pop() else {
            return;
        };
        self.open_tab_with(&url, &title, false);
    }

    fn duplicate_tab(&mut self) {
        let Some(tab) = self.tabs.active_tab() else {
            return;
        };
        let (url, title, private) = (tab.url.clone(), tab.title.clone(), tab.private);
        self.open_tab_with(&url, &title, private);
    }

    fn toggle_split(&mut self) {
        if self.split.take().is_some() {
            self.apply_bounds();
            self.show_active();
            self.push_state();
            return;
        }
        let active = self.tabs.active();
        let Some(other) = self.tabs.ids().into_iter().find(|id| Some(*id) != active) else {
            self.push_call("toast", &"splitNeedsTab");
            return;
        };
        self.wake_tab(other);
        self.split = Some(other);
        self.apply_bounds();
        self.show_active();
        self.push_state();
    }

    fn open_download(&self, path: &str, folder: bool) {
        let Some(dir) = self.profile.download_dir() else {
            return;
        };
        let Ok(target) = std::fs::canonicalize(path) else {
            return;
        };
        let Ok(root) = std::fs::canonicalize(&dir) else {
            return;
        };
        if !target.starts_with(&root) {
            return;
        }
        let target = if folder {
            target.parent().unwrap_or(&target).to_path_buf()
        } else {
            target
        };

        #[cfg(target_os = "linux")]
        {
            let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
        }
        #[cfg(windows)]
        {
            if folder {
                let _ = std::process::Command::new("explorer").arg(&target).spawn();
            } else {
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", ""])
                    .arg(&target)
                    .spawn();
            }
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            let _ = (target, folder);
        }
    }

    fn unlock_copy(&self) {
        if let Some(view) = self.tabs.active().and_then(|id| self.views.get(&id)) {
            let _ = view.evaluate_script(UNLOCK_COPY_SCRIPT);
        }
        self.push_call("toast", &"copyUnlocked");
    }

    fn clear_site_data(&mut self) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        if let Some(view) = self.views.get(&id)
            && let Err(error) = view.clear_all_browsing_data()
        {
            eprintln!("zolt: cannot clear site data: {error}");
            return;
        }
        self.reload();
        self.push_call("toast", &"dataCleared");
    }

    fn import_bookmarks(&mut self) {
        let Some(storage) = &self.storage else {
            return;
        };
        let mut found = Vec::new();
        for path in bookmark_sources() {
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            collect_bookmarks(&value, &mut found);
        }
        let mut seen = std::collections::HashSet::new();
        let mut imported = 0usize;
        for (title, url) in found {
            if !seen.insert(url.clone()) {
                continue;
            }
            if storage.add_bookmark(&url, &title).unwrap_or(false) {
                imported += 1;
            }
        }
        self.push_call("importDone", &imported);
        if self.panel == Some(PanelKind::Bookmarks) {
            self.load_panel(PanelKind::Bookmarks);
        }
    }

    fn toggle_pin(&mut self, id: TabId) {
        let pinned = self.tabs.get(id).is_some_and(|tab| tab.pinned);
        if self.tabs.set_pinned(id, !pinned) {
            self.push_state();
            self.save_session();
        }
    }

    fn toggle_fullscreen(&mut self) {
        if !self.fullscreen {
            self.panel = None;
        }
        self.fullscreen = !self.fullscreen;
        self.window.set_fullscreen(if self.fullscreen {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        });
        self.apply_bounds();
        self.push_state();
    }

    fn print_page(&self) {
        if let Some(view) = self.tabs.active().and_then(|id| self.views.get(&id)) {
            let _ = view.print();
        }
    }

    fn open_devtools(&self) {
        if let Some(view) = self.tabs.active().and_then(|id| self.views.get(&id)) {
            view.open_devtools();
        }
    }

    fn toggle_reader(&mut self) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        let Some(view) = self.views.get(&id) else {
            return;
        };
        let _ = view.evaluate_script("window.__zoltReaderToggle && window.__zoltReaderToggle();");
    }

    fn top_sites(&self) -> Vec<(String, String)> {
        let Some(storage) = &self.storage else {
            return Vec::new();
        };
        let Ok(history) = storage.history(200) else {
            return Vec::new();
        };
        let mut seen = std::collections::HashSet::new();
        let mut sites = Vec::new();
        for entry in history {
            if !entry.url.starts_with("https://") {
                continue;
            }
            if !seen.insert(entry.url.clone()) {
                continue;
            }
            sites.push((entry.title, entry.url));
            if sites.len() == 6 {
                break;
            }
        }
        sites
    }

    fn suggest(&self, query: &str) {
        let Some(storage) = &self.storage else {
            self.push_call("suggestions", &Vec::<SuggestEntry>::new());
            return;
        };
        let query: String = query.chars().take(128).collect();
        match storage.suggestions(&query, 8) {
            Ok(entries) => self.push_call("suggestions", &entries),
            Err(error) => {
                eprintln!("zolt: suggestions failed: {error}");
                self.push_call("suggestions", &Vec::<SuggestEntry>::new());
            }
        }
    }

    fn remove_bookmark(&mut self, url: &str) {
        let Some(storage) = &self.storage else {
            return;
        };
        if let Err(error) = storage.remove_bookmark(url) {
            eprintln!("zolt: cannot remove bookmark: {error}");
            return;
        }
        self.push_state();
        if self.panel == Some(PanelKind::Bookmarks) {
            self.load_panel(PanelKind::Bookmarks);
        }
    }

    fn navigate(&mut self, input: &str) {
        if input.len() > MAX_ADDRESS_BYTES {
            return;
        }
        let Some(id) = self.tabs.active() else {
            return;
        };
        let Ok(target) = resolve_address(input) else {
            return;
        };
        let mut url = match target {
            AddressTarget::Url(url) => url,
            AddressTarget::Search(query) => search_url(&query, self.profile.settings.search_engine),
        };
        if self.profile.settings.https_only && url.starts_with("http://") {
            url.replace_range(..4, "https");
        }
        if self.profile.settings.strip_tracking_params {
            url = zolt_adblock::strip_tracking_params(&url);
        }

        if let Some(meta) = self.tabs.get_mut(id) {
            meta.loading = true;
            meta.url = display_url(&url).unwrap_or_default().to_owned();
        }
        self.wake_tab(id);
        if let Some(view) = self.views.get(&id) {
            let result = if self.profile.settings.do_not_track {
                let mut headers = HeaderMap::new();
                headers.insert("DNT", HeaderValue::from_static("1"));
                headers.insert("Sec-GPC", HeaderValue::from_static("1"));
                view.load_url_with_headers(&url, headers)
            } else {
                view.load_url(&url)
            };
            if result.is_err()
                && let Some(meta) = self.tabs.get_mut(id)
            {
                meta.loading = false;
            }
            let _ = view.focus();
        }
        self.push_state();
    }

    fn go_back(&mut self) {
        self.navigate_history(false);
    }

    fn go_forward(&mut self) {
        self.navigate_history(true);
    }

    fn navigate_history(&mut self, forward: bool) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        if let Some(view) = self.views.get(&id) {
            let result = if forward {
                view.go_forward()
            } else {
                view.go_back()
            };
            if result.is_ok() {
                let _ = view.focus();
            }
        }
    }

    fn reload(&mut self) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        if let Some(meta) = self.tabs.get_mut(id) {
            meta.loading = true;
        }
        if let Some(view) = self.views.get(&id) {
            if view.reload().is_err()
                && let Some(meta) = self.tabs.get_mut(id)
            {
                meta.loading = false;
            }
            let _ = view.focus();
        }
        self.push_state();
    }

    fn open_tab(&mut self) {
        self.open_tab_with("", "New Tab", false);
    }

    fn open_private_tab(&mut self) {
        self.open_tab_with("", "Private", true);
    }

    fn open_tab_with(&mut self, url: &str, title: &str, private: bool) {
        self.panel = None;
        let id = self.tabs.add_full(url, title, private, false);
        if let Err(error) = self.create_view(id, url) {
            eprintln!("zolt: failed to create tab: {error}");
            self.tabs.close(id);
            return;
        }
        self.show_active();
        self.enforce_cap();
        self.push_state();
        self.save_session();
    }

    fn close_tab(&mut self, id: TabId) {
        let closed = self.tabs.get(id).and_then(|tab| {
            (!tab.private && !tab.url.is_empty()).then(|| (tab.url.clone(), tab.title.clone()))
        });
        if let Some(tab) = closed {
            self.closed.push(tab);
            if self.closed.len() > 25 {
                self.closed.remove(0);
            }
        }
        if !self.tabs.close(id) {
            return;
        }
        self.views.remove(&id);
        self.last_used.remove(&id);
        if self.split == Some(id) {
            self.split = None;
        }

        if self.tabs.is_empty() {
            self.open_tab();
            return;
        }

        self.show_active();
        self.push_state();
        self.save_session();
    }

    fn activate_tab(&mut self, id: TabId) {
        if !self.tabs.activate(id) {
            return;
        }
        if self.split == Some(id) {
            self.split = None;
        }
        self.wake_tab(id);
        self.last_used.insert(id, Instant::now());
        self.show_active();
        self.enforce_cap();
        self.push_state();
        self.save_session();
    }

    fn show_active(&mut self) {
        let active = self.tabs.active();
        let visible = self.panel.is_none() && !self.fullscreen;
        for (id, view) in &self.views {
            let shown = Some(*id) == active || self.split == Some(*id);
            let _ = view.set_visible(visible && shown);
        }
        if visible && let Some(view) = active.and_then(|id| self.views.get(&id)) {
            let _ = view.focus();
        }
        self.update_window_title();
    }

    fn open_panel(&mut self, kind: PanelKind) {
        if self.fullscreen {
            self.toggle_fullscreen();
        }
        self.panel = Some(kind);
        self.apply_bounds();
        let _ = self.ui.focus();
        self.push_state();
        self.load_panel(kind);
    }

    fn close_panel(&mut self) {
        if self.panel.take().is_none() {
            return;
        }
        self.apply_bounds();
        self.show_active();
        self.push_state();
    }

    fn load_panel(&self, kind: PanelKind) {
        match kind {
            PanelKind::Bookmarks => {
                match self.storage.as_ref().map(|storage| storage.bookmarks(500)) {
                    Some(Ok(bookmarks)) => self.push_call("bookmarks", &bookmarks),
                    Some(Err(error)) => eprintln!("zolt: cannot read bookmarks: {error}"),
                    None => self.push_call("bookmarks", &Vec::<Bookmark>::new()),
                }
            }
            PanelKind::History => match self.storage.as_ref().map(|storage| storage.history(300)) {
                Some(Ok(history)) => self.push_call("history", &history),
                Some(Err(error)) => eprintln!("zolt: cannot read history: {error}"),
                None => self.push_call("history", &Vec::<HistoryEntry>::new()),
            },
            PanelKind::Downloads => self.push_downloads(),
            PanelKind::Settings => self.push_call("settings", &self.profile.settings),
            PanelKind::Menu => self.push_state(),
            PanelKind::Site => {
                let active = self.tabs.active_tab();
                let info = SiteInfo {
                    url: active.map(|tab| tab.url.clone()).unwrap_or_default(),
                    secure: active.is_some_and(|tab| tab.url.starts_with("https://")),
                    private: active.is_some_and(|tab| tab.private),
                    zoom: active
                        .and_then(|tab| self.zooms.get(&tab.id).copied())
                        .unwrap_or(1.0),
                    live_tabs: self.views.len(),
                    memory_mb: process_memory_mb(),
                    engine: if cfg!(windows) {
                        "WebView2"
                    } else {
                        "WebKitGTK"
                    },
                    blocked: self.blocked,
                };
                self.push_call("site", &info);
            }
        }
    }

    fn push_downloads(&self) {
        self.push_call("downloads", &self.downloads);
    }

    fn zoom_by(&mut self, delta: f64) {
        let current = self.current_zoom();
        self.set_zoom(current + delta);
    }

    fn current_zoom(&self) -> f64 {
        self.tabs
            .active()
            .and_then(|id| self.zooms.get(&id).copied())
            .unwrap_or(1.0)
    }

    fn set_zoom(&mut self, zoom: f64) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        let zoom = (zoom * 10.0).round() / 10.0;
        let zoom = zoom.clamp(0.5, 2.0);
        self.zooms.insert(id, zoom);
        if let Some(view) = self.views.get(&id) {
            let _ = view.zoom(zoom);
        }
        self.push_state();
    }

    fn find(&mut self, query: &str, forward: bool, first: bool) {
        let Some(view) = self.tabs.active().and_then(|id| self.views.get(&id)) else {
            return;
        };
        let query: String = query.chars().take(256).collect();
        let Ok(query) = serde_json::to_string(&query) else {
            return;
        };
        let backwards = if forward { "false" } else { "true" };
        let wrap = if first { "false" } else { "true" };
        let script =
            format!("window.find({query}, false, {backwards}, {wrap}, false, false, true);");
        let _ = view.evaluate_script(&script);
    }

    fn open_url(&mut self, url: &str) {
        if display_url(url).is_none() {
            return;
        }
        self.close_panel();
        self.navigate(url);
    }

    fn toggle_bookmark(&mut self) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        let Some(storage) = &self.storage else {
            return;
        };
        let Some(meta) = self.tabs.get(id) else {
            return;
        };
        if meta.url.is_empty() {
            return;
        }

        match storage.toggle_bookmark(&meta.url, &meta.title) {
            Ok(added) => {
                self.push_state();
                self.push_call(
                    "toast",
                    &if added {
                        "bookmarkAdded"
                    } else {
                        "bookmarkRemoved"
                    },
                );
                if self.panel == Some(PanelKind::Bookmarks) {
                    self.load_panel(PanelKind::Bookmarks);
                }
            }
            Err(error) => eprintln!("zolt: cannot update bookmark: {error}"),
        }
    }

    fn toggle_mute(&mut self) {
        let Some(id) = self.tabs.active() else {
            return;
        };
        let Some(meta) = self.tabs.get_mut(id) else {
            return;
        };
        meta.muted = !meta.muted;
        let muted = meta.muted;
        if let Some(view) = self.views.get(&id) {
            let _ = view.evaluate_script(&mute_script(muted));
        }
        self.push_state();
        self.save_session();
    }

    fn update_settings(&mut self, value: serde_json::Value) {
        let Ok(mut next) = serde_json::from_value::<Settings>(value) else {
            eprintln!("zolt: rejected invalid settings");
            return;
        };
        next.max_live_tabs = next.max_live_tabs.clamp(2, 20);
        next.sleep_after_seconds = next.sleep_after_seconds.min(24 * 60 * 60);
        let scripts_changed = next.user_scripts != self.profile.settings.user_scripts;
        self.profile.settings = next;
        self.profile.save_settings();

        if scripts_changed {
            self.user_scripts = if self.profile.settings.user_scripts {
                self.profile.user_scripts()
            } else {
                Vec::new()
            };
        }
        self.enforce_cap();
        self.push_state();
        if self.panel == Some(PanelKind::Settings) {
            self.load_panel(PanelKind::Settings);
        }
    }

    fn clear_history(&mut self) {
        let Some(storage) = &self.storage else {
            return;
        };
        if let Err(error) = storage.clear_history() {
            eprintln!("zolt: cannot clear history: {error}");
            return;
        }
        if self.panel == Some(PanelKind::History) {
            self.load_panel(PanelKind::History);
        }
    }

    fn record_visit(&self, id: TabId) {
        let Some(storage) = &self.storage else {
            return;
        };
        let Some(meta) = self.tabs.get(id) else {
            return;
        };
        if meta.url.is_empty() || meta.private {
            return;
        }
        if let Err(error) = storage.record_visit(&meta.url, &meta.title) {
            eprintln!("zolt: cannot record history: {error}");
        }
    }

    fn refresh_tab(&mut self, id: TabId) {
        let values = match self.views.get(&id) {
            Some(view) => {
                let url = view
                    .url()
                    .ok()
                    .and_then(|url| display_url(&url).map(str::to_owned));
                let back = view.can_go_back().unwrap_or(false);
                let forward = view.can_go_forward().unwrap_or(false);
                Some((url, back, forward))
            }
            None => None,
        };

        let Some((url, back, forward)) = values else {
            return;
        };
        if let Some(meta) = self.tabs.get_mut(id) {
            if let Some(url) = url {
                meta.url = url;
            }
            meta.can_go_back = back;
            meta.can_go_forward = forward;
        }
    }

    fn update_window_title(&self) {
        let title = self
            .tabs
            .active_tab()
            .map(|tab| tab.title.trim())
            .filter(|title| !title.is_empty())
            .unwrap_or("Zolt");

        let private = self.tabs.active_tab().is_some_and(|tab| tab.private);
        let window_title = if title == "Zolt" {
            "Zolt".to_owned()
        } else if private {
            format!("{title} — Zolt (Private)")
        } else {
            format!("{title} — Zolt")
        };
        self.window.set_title(&window_title);
    }

    fn state(&self) -> UiState {
        let active = self.tabs.active_tab();
        let bookmarked = match (&self.storage, active) {
            (Some(storage), Some(tab)) if !tab.url.is_empty() => {
                storage.is_bookmarked(&tab.url).unwrap_or(false)
            }
            _ => false,
        };

        UiState {
            url: active.map(|tab| tab.url.clone()).unwrap_or_default(),
            title: active
                .map(|tab| tab.title.clone())
                .unwrap_or_else(|| "Zolt".to_owned()),
            loading: active.map(|tab| tab.loading).unwrap_or(false),
            can_go_back: active.map(|tab| tab.can_go_back).unwrap_or(false),
            can_go_forward: active.map(|tab| tab.can_go_forward).unwrap_or(false),
            bookmarked,
            panel: self.panel,
            tabs: self
                .tabs
                .iter()
                .map(|tab| TabView {
                    id: tab.id,
                    title: tab.title.clone(),
                    url: tab.url.clone(),
                    loading: tab.loading,
                    sleeping: !self.views.contains_key(&tab.id),
                    zoom: self.zooms.get(&tab.id).copied().unwrap_or(1.0),
                    muted: tab.muted,
                    pinned: tab.pinned,
                    private: tab.private,
                    split: self.split == Some(tab.id),
                })
                .collect(),
            active_id: self.tabs.active(),
            live_tabs: self.views.len(),
            memory_mb: process_memory_mb(),
            theme: self.profile.settings.theme.as_str(),
            language: self.profile.settings.language.as_str(),
            fullscreen: self.fullscreen,
            private: active.is_some_and(|tab| tab.private),
            split: self.split,
        }
    }

    fn push_state(&self) {
        if !self.ui_ready {
            return;
        }
        let Ok(json) = serde_json::to_string(&self.state()) else {
            return;
        };
        let script = format!("window.zolt.update({json});");
        let _ = self.ui.evaluate_script(&script);
    }

    fn push_call<T: Serialize>(&self, function: &str, value: &T) {
        if !self.ui_ready {
            return;
        }
        let Ok(json) = serde_json::to_string(value) else {
            return;
        };
        let script = format!("window.zolt.{function}({json});");
        let _ = self.ui.evaluate_script(&script);
    }

    fn save_session(&self) {
        if !self.profile.settings.restore_session {
            return;
        }
        let mut session = self.tabs.session();
        for tab in &mut session.tabs {
            if let Some(zoom) = self.zooms.get(&tab.id) {
                tab.zoom = *zoom;
            }
        }
        self.profile.save_session(&session);
    }

    fn apply_bounds(&self) {
        let size = self
            .window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor());

        if self.fullscreen {
            let _ = self.ui.set_visible(false);
            let (_, content_bounds) = rects(size.width, size.height, 0.0);
            for view in self.views.values() {
                let _ = view.set_bounds(content_bounds);
                let _ = view.set_visible(false);
            }
            return;
        }

        let mut chrome_height = zolt_core::layout::CHROME_HEIGHT;
        if self.find_open {
            chrome_height += FINDBAR_HEIGHT;
        }
        chrome_height = chrome_height.min((size.height - 1.0).max(1.0));

        // Panels take over the whole window and content views are hidden, so
        // opening a panel never resizes or reflows page content.
        let (ui_bounds, content_bounds) = if self.panel.is_some() {
            (
                to_wry_rect(chrome_rect(size.width, size.height, size.height)),
                to_wry_rect(content_rect(
                    size.width,
                    size.height,
                    zolt_core::layout::CHROME_HEIGHT,
                )),
            )
        } else {
            rects(size.width, size.height, chrome_height)
        };

        let _ = self.ui.set_visible(true);
        let _ = self.ui.set_bounds(ui_bounds);

        let active = self.tabs.active();
        let split = self
            .split
            .filter(|id| self.panel.is_none() && Some(*id) != active);
        let layout = content_rect(size.width, size.height, zolt_core::layout::CHROME_HEIGHT);
        if self.find_open {
            // Keep the split geometry inside the area below the find bar.
            let top = zolt_core::layout::CHROME_HEIGHT + FINDBAR_HEIGHT;
            let height = (size.height - top).max(0.0);
            let half = (size.width / 2.0).floor();
            let left = to_wry_rect(LayoutRect::new(0.0, top, half, height));
            let right = to_wry_rect(LayoutRect::new(
                half + 1.0,
                top,
                size.width - half - 1.0,
                height,
            ));
            for (id, view) in &self.views {
                let bounds = if Some(*id) == active {
                    left
                } else if Some(*id) == split {
                    right
                } else {
                    content_bounds
                };
                let _ = view.set_bounds(bounds);
                let _ = view.set_visible(
                    self.panel.is_none() && (Some(*id) == active || Some(*id) == split),
                );
            }
            return;
        }

        for (id, view) in &self.views {
            let bounds = if split.is_some() && Some(*id) == active {
                to_wry_rect(LayoutRect::new(
                    layout.x,
                    layout.y,
                    (layout.width / 2.0).floor(),
                    layout.height,
                ))
            } else if split == Some(*id) {
                let half = (layout.width / 2.0).floor();
                to_wry_rect(LayoutRect::new(
                    layout.x + half + 1.0,
                    layout.y,
                    layout.width - half - 1.0,
                    layout.height,
                ))
            } else {
                content_bounds
            };
            let _ = view.set_bounds(bounds);
            let _ = view
                .set_visible(self.panel.is_none() && (Some(*id) == active || Some(*id) == split));
        }
    }

    fn resize(&mut self, _size: PhysicalSize<u32>) {
        self.apply_bounds();
    }
}

#[derive(Debug)]
enum SurfaceError {
    Engine(zolt_engine::SurfaceError),
}

impl std::fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Engine(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SurfaceError {}

impl From<zolt_engine::SurfaceError> for SurfaceError {
    fn from(error: zolt_engine::SurfaceError) -> Self {
        Self::Engine(error)
    }
}

fn main() {
    let mut builder = EventLoopBuilder::<UserEvent>::with_user_event();
    let event_loop = builder.build();
    let proxy = event_loop.create_proxy();

    let window = match WindowBuilder::new()
        .with_title("Zolt")
        .with_inner_size(LogicalSize::new(INITIAL_WIDTH, INITIAL_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_window_icon(app_icon())
        .build(&event_loop)
    {
        Ok(window) => window,
        Err(error) => {
            eprintln!("zolt: failed to create window: {error}");
            std::process::exit(1);
        }
    };

    let mut browser = match Browser::new(window, proxy) {
        Ok(browser) => browser,
        Err(error) => {
            eprintln!("zolt: failed to create browser: {error}");
            std::process::exit(1);
        }
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + TICK_INTERVAL);

        match event {
            Event::NewEvents(_) => browser.tick(),
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                browser.save_session();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } => browser.resize(size),
            Event::UserEvent(event) => browser.handle(event),
            _ => {}
        }
    });
}

fn bounds(window: &Window) -> (Rect, Rect) {
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    rects(size.width, size.height, zolt_core::layout::CHROME_HEIGHT)
}

fn rects(width: f64, height: f64, chrome_height: f64) -> (Rect, Rect) {
    (
        to_wry_rect(chrome_rect(width, height, chrome_height)),
        to_wry_rect(content_rect(width, height, chrome_height)),
    )
}

fn ui_locale(language: Language) -> &'static str {
    match language {
        Language::En => "en",
        Language::Ru => "ru",
        Language::Auto => {
            let value = std::env::var("LC_ALL")
                .or_else(|_| std::env::var("LC_CTYPE"))
                .or_else(|_| std::env::var("LANG"))
                .unwrap_or_default();
            if value.to_ascii_lowercase().starts_with("ru") {
                "ru"
            } else {
                "en"
            }
        }
    }
}

fn start_page(engine: SearchEngine, language: Language, sites: &[(String, String)]) -> String {
    let lang = ui_locale(language);
    let (title, browser, placeholder, hint) = if lang == "ru" {
        (
            "Новая вкладка",
            "Браузер",
            "Поиск в интернете",
            "<kbd>Ctrl</kbd>+<kbd>K</kbd> открывает меню команд. <kbd>Ctrl</kbd>+<kbd>L</kbd> переводит фокус в адресную строку.",
        )
    } else {
        (
            "New Tab",
            "Browser",
            "Search the web",
            "<kbd>Ctrl</kbd>+<kbd>K</kbd> opens the command menu. <kbd>Ctrl</kbd>+<kbd>L</kbd> focuses the address bar.",
        )
    };
    let sites = sites
        .iter()
        .map(|(title, url)| {
            let label = if title.trim().is_empty() { url } else { title };
            format!(
                "<a href=\"{}\">{}</a>",
                escape_html(url),
                escape_html(label)
            )
        })
        .collect::<String>();
    assets::START_PAGE
        .replace("{{engine}}", engine.base_url())
        .replace("{{lang}}", lang)
        .replace("{{title}}", title)
        .replace("{{browser}}", browser)
        .replace("{{placeholder}}", placeholder)
        .replace("{{hint}}", hint)
        .replace("{{topsites}}", &sites)
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

const UNLOCK_COPY_SCRIPT: &str = r#"(() => {
  for (const element of document.querySelectorAll("*")) {
    element.style.setProperty("user-select", "text", "important");
    element.style.setProperty("-webkit-user-select", "text", "important");
    element.oncopy = null;
    element.oncontextmenu = null;
    element.onselectstart = null;
    element.onmousedown = null;
  }
  document.addEventListener("contextmenu", (event) => event.stopPropagation(), true);
})();"#;

fn cosmetic_script(enabled: bool) -> String {
    if !enabled {
        return String::new();
    }
    let css =
        serde_json::to_string(zolt_adblock::COSMETIC_CSS).unwrap_or_else(|_| "\"\"".to_owned());
    format!(
        "(() => {{
  const css = {css};
  const apply = () => {{
    if (document.getElementById('zolt-cosmetic')) return;
    const style = document.createElement('style');
    style.id = 'zolt-cosmetic';
    style.textContent = css;
    (document.head || document.documentElement).append(style);
  }};
  if (document.readyState === 'loading') {{
    document.addEventListener('DOMContentLoaded', apply, {{ once: true }});
  }} else {{
    apply();
  }}
}})();"
    )
}

fn shortcut_script() -> &'static str {
    r#"(() => {
  if (window.__zoltShortcuts) return;
  window.__zoltShortcuts = true;
  let last = 0;
  const send = (name) => {
    const now = Date.now();
    if (now - last < 60) return;
    last = now;
    try { location.href = "zolt-action:" + name + "?n=" + now; } catch (_) {}
  };
  document.addEventListener("keydown", (event) => {
    if (event.defaultPrevented || event.isComposing) return;
    const key = event.key;
    const lower = key.toLowerCase();
    const ctrl = event.ctrlKey || event.metaKey;
    if (key === "F5") { event.preventDefault(); send("reload"); return; }
    if (key === "F9") { event.preventDefault(); send("reader"); return; }
    if (key === "F11") { event.preventDefault(); send("fullscreen"); return; }
    if (key === "F12") { event.preventDefault(); send("devtools"); return; }
    if (event.altKey && key === "ArrowLeft") { event.preventDefault(); send("back"); return; }
    if (event.altKey && key === "ArrowRight") { event.preventDefault(); send("forward"); return; }
    if (!ctrl || event.altKey) return;
    if (key === "Tab") { event.preventDefault(); send(event.shiftKey ? "prevTab" : "nextTab"); return; }
    if (key === "PageDown") { event.preventDefault(); send("nextTab"); return; }
    if (key === "PageUp") { event.preventDefault(); send("prevTab"); return; }
    if (/^[1-9]$/.test(key)) { event.preventDefault(); send(key === "9" ? "activateLast" : "activateIndex" + key); return; }
    if (event.shiftKey) {
      if (lower === "t") send("reopenTab");
      else if (lower === "n") send("newPrivateTab");
      else if (lower === "b") send("bookmarks");
      else if (lower === "i") send("devtools");
      return;
    }
    const map = {
      t: "newTab", w: "closeTab", l: "focusAddress", r: "reload", f: "find",
      h: "history", j: "downloads", d: "toggleBookmark", p: "print",
      "=": "zoomIn", "+": "zoomIn", "-": "zoomOut", "0": "zoomReset"
    };
    const action = map[lower];
    if (action) { event.preventDefault(); send(action); }
  }, true);
})();"#
}

fn reader_script() -> &'static str {
    r#"(() => {
  if (window.__zoltReaderToggle) return;
  window.__zoltReaderToggle = () => {
    const existing = document.getElementById("zolt-reader");
    if (existing) {
      existing.remove();
      document.documentElement.style.overflow = "";
      return false;
    }
    const candidates = Array.from(document.querySelectorAll(
      "article, main, [role=main], .post, .article, .content, #content"
    ));
    let best = null;
    let bestScore = 0;
    for (const element of candidates) {
      const text = element.innerText || "";
      const score = text.length + element.querySelectorAll("p").length * 180;
      if (score > bestScore) { best = element; bestScore = score; }
    }
    if (!best || bestScore < 500) return false;
    const root = document.createElement("div");
    root.id = "zolt-reader";
    const style = document.createElement("style");
    style.textContent = `
      #zolt-reader{position:fixed;inset:0;z-index:2147483647;overflow:auto;
        background:#0b0b0c;color:#f2f2f2;padding:56px 20px;font:18px/1.75 Georgia,serif}
      #zolt-reader article{max-width:720px;margin:0 auto}
      #zolt-reader img{max-width:100%;height:auto;border-radius:6px}
      #zolt-reader a{color:#f2f2f2}
      #zolt-reader h1,#zolt-reader h2{line-height:1.25}
      @media (prefers-color-scheme: light){
        #zolt-reader{background:#fafafa;color:#111}
        #zolt-reader a{color:#111}
      }`;
    const article = document.createElement("article");
    const clone = best.cloneNode(true);
    clone.querySelectorAll("script,style,iframe,form,nav,aside,button").forEach((node) => node.remove());
    article.append(...clone.childNodes);
    root.append(style, article);
    document.documentElement.style.overflow = "hidden";
    document.body.append(root);
    return true;
  };
})();"#
}

fn app_icon() -> Option<Icon> {
    const SIZE: u32 = 64;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = (x as f64 + 0.5 - 32.0).abs();
            let dy = (y as f64 + 0.5 - 32.0).abs();
            let inside = dx <= 26.0 && dy <= 26.0 && (dx - 26.0).max(dy - 26.0) <= 6.0
                || (dx <= 20.0 && dy <= 20.0);
            if !inside {
                continue;
            }
            let index = ((y * SIZE + x) * 4) as usize;
            let z = (x as f64 - 18.0).abs() < 14.0
                && ((18..=24).contains(&y)
                    || (40..=46).contains(&y)
                    || ((24..40).contains(&y) && (x as i32 - (46 - (y as i32 - 24))).abs() < 4));
            let value = if z { 245 } else { 12 };
            rgba[index] = value;
            rgba[index + 1] = value;
            rgba[index + 2] = value;
            rgba[index + 3] = 255;
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).ok()
}

fn media_script(block_autoplay: bool, muted: bool) -> String {
    format!(
        "(() => {{
  window.__zoltMuted = {muted};
  const applyMute = () => {{
    if (!window.__zoltMuted) return;
    document.querySelectorAll('audio,video').forEach((media) => {{ media.muted = true; }});
  }};
  window.__zoltApplyMute = applyMute;
  document.addEventListener('DOMContentLoaded', applyMute);
  if ({block_autoplay} && !window.__zoltAutoplayGuard) {{
    window.__zoltAutoplayGuard = true;
    const nativePlay = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {{
      const activation = navigator.userActivation;
      if (activation && !activation.hasBeenActive) {{
        return Promise.reject(new DOMException('Autoplay blocked', 'NotAllowedError'));
      }}
      return nativePlay.apply(this, arguments);
    }};
  }}
}})();"
    )
}

fn mute_script(muted: bool) -> String {
    format!("window.__zoltMuted = {muted}; window.__zoltApplyMute && window.__zoltApplyMute();")
}

fn bookmark_sources() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    #[cfg(target_os = "linux")]
    {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return paths;
        };
        for relative in [
            ".config/google-chrome/Default/Bookmarks",
            ".config/chromium/Default/Bookmarks",
            ".config/microsoft-edge/Default/Bookmarks",
            ".config/BraveSoftware/Brave-Browser/Default/Bookmarks",
        ] {
            paths.push(home.join(relative));
        }
    }

    #[cfg(windows)]
    {
        let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            return paths;
        };
        for relative in [
            "Google/Chrome/User Data/Default/Bookmarks",
            "Microsoft/Edge/User Data/Default/Bookmarks",
            "BraveSoftware/Brave-Browser/User Data/Default/Bookmarks",
        ] {
            paths.push(base.join(relative));
        }
    }

    paths
}

fn collect_bookmarks(value: &serde_json::Value, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::Object(object) => {
            if object.get("type").and_then(|value| value.as_str()) == Some("url")
                && let (Some(name), Some(url)) = (
                    object.get("name").and_then(|value| value.as_str()),
                    object.get("url").and_then(|value| value.as_str()),
                )
                && url.starts_with("http")
            {
                out.push((name.to_owned(), url.to_owned()));
            }
            for child in object.values() {
                collect_bookmarks(child, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_bookmarks(item, out);
            }
        }
        _ => {}
    }
}

fn file_name(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or("");
    let name: String = last
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() || name == "." || name == ".." {
        "download".to_owned()
    } else {
        name
    }
}

fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_owned();
    }
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("download");
    let extension = path.extension().and_then(|ext| ext.to_str());
    for index in 1..1000 {
        let candidate = match extension {
            Some(extension) => path.with_file_name(format!("{stem} ({index}).{extension}")),
            None => path.with_file_name(format!("{stem} ({index})")),
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_owned()
}

fn process_memory_mb() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let Ok(statm) = std::fs::read_to_string("/proc/self/statm") else {
            return 0;
        };
        let pages: u64 = statm
            .split_whitespace()
            .nth(1)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        pages.saturating_mul(4096) / (1024 * 1024)
    }

    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

fn to_wry_rect(rect: LayoutRect) -> Rect {
    Rect {
        position: LogicalPosition::new(rect.x, rect.y).into(),
        // Webview backends dislike zero-sized bounds during a shrinking window.
        size: WryLogicalSize::new(rect.width.max(1.0), rect.height.max(1.0)).into(),
    }
}
