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
    window::{Window, WindowBuilder},
};
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionResponse, Rect, WebContext, WebView,
    WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize as WryLogicalSize},
    http::{HeaderMap, HeaderValue, Request},
};
use zolt_core::{
    address::{AddressTarget, resolve_address, search_url},
    layout::{Rect as LayoutRect, chrome_rect, content_rect},
    memory::{LiveTab, tabs_to_sleep},
    navigation::{display_url, is_allowed_content_url, is_trusted_ui_url},
    tab::{TabId, Tabs},
};
use zolt_engine::Surface;
use zolt_storage::{Bookmark, HistoryEntry, Profile, Settings, Storage};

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
        let user_scripts = if self.profile.settings.user_scripts {
            self.user_scripts.clone()
        } else {
            Vec::new()
        };

        let nav_proxy = self.proxy.clone();
        let title_proxy = self.proxy.clone();
        let load_proxy = self.proxy.clone();

        let builder = WebViewBuilder::new_with_web_context(&mut self.content_context)
            .with_bounds(content_bounds)
            .with_visible(false)
            .with_navigation_handler(move |url| {
                if !is_allowed_content_url(&url) {
                    return false;
                }
                if block_trackers && zolt_adblock::is_tracker(&url) {
                    eprintln!("zolt: blocked tracker {url}");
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
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_initialization_script(media_script(block_autoplay, muted));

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
            builder.with_html(assets::START_PAGE)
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
        if self.tabs.active() == Some(id) {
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
            IpcCommand::CloseTab { id } => self.close_tab(id),
            IpcCommand::ActivateTab { id } => self.activate_tab(id),
            IpcCommand::ShowPanel { kind } => self.open_panel(kind),
            IpcCommand::ClosePanel => self.close_panel(),
            IpcCommand::ToggleBookmark => self.toggle_bookmark(),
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
            IpcCommand::OpenFind => {
                if !self.find_open {
                    self.find_open = true;
                    self.apply_bounds();
                }
            }
            IpcCommand::CloseFind => {
                if self.find_open {
                    self.find_open = false;
                    self.apply_bounds();
                }
            }
            IpcCommand::ClearDownloads => {
                self.downloads.clear();
                if self.panel == Some(PanelKind::Downloads) {
                    self.push_downloads();
                }
            }
            IpcCommand::ToggleMute => self.toggle_mute(),
            IpcCommand::UpdateSettings { settings } => self.update_settings(settings),
            IpcCommand::UiReady => eprintln!("zolt: ui script ready"),
            IpcCommand::UiError { message } => {
                let message: String = message.chars().take(512).collect();
                eprintln!("zolt: ui error: {message}");
            }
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
        self.panel = None;
        self.apply_bounds();
        let id = self.tabs.add("", "New Tab");
        if let Err(error) = self.create_view(id, "") {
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
        if !self.tabs.close(id) {
            return;
        }
        self.views.remove(&id);
        self.last_used.remove(&id);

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
        self.wake_tab(id);
        self.last_used.insert(id, Instant::now());
        self.show_active();
        self.enforce_cap();
        self.push_state();
        self.save_session();
    }

    fn show_active(&mut self) {
        let active = self.tabs.active();
        for (id, view) in &self.views {
            let _ = view.set_visible(Some(*id) == active);
        }
        if let Some(view) = active.and_then(|id| self.views.get(&id)) {
            let _ = view.focus();
        }
        self.update_window_title();
    }

    fn open_panel(&mut self, kind: PanelKind) {
        self.panel = Some(kind);
        self.apply_bounds();
        self.push_state();
        self.load_panel(kind);
    }

    fn close_panel(&mut self) {
        if self.panel.take().is_none() {
            return;
        }
        self.apply_bounds();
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
            Ok(_) => {
                self.push_state();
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
        if meta.url.is_empty() {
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

        let window_title = if title == "Zolt" {
            "Zolt".to_owned()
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
                })
                .collect(),
            active_id: self.tabs.active(),
            live_tabs: self.views.len(),
            memory_mb: process_memory_mb(),
            theme: self.profile.settings.theme.as_str(),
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
        if self.profile.settings.restore_session {
            self.profile.save_session(&self.tabs.session());
        }
    }

    fn apply_bounds(&self) {
        let size = self
            .window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor());

        let mut chrome_height = if self.panel.is_some() {
            (size.height * 0.55).clamp(
                zolt_core::layout::CHROME_HEIGHT,
                (size.height - 1.0).max(zolt_core::layout::CHROME_HEIGHT),
            )
        } else {
            zolt_core::layout::CHROME_HEIGHT
        };
        if self.find_open {
            chrome_height = (chrome_height + FINDBAR_HEIGHT).min((size.height - 1.0).max(1.0));
        }

        let (ui_bounds, content_bounds) = rects(size.width, size.height, chrome_height);
        let _ = self.ui.set_bounds(ui_bounds);
        for view in self.views.values() {
            let _ = view.set_bounds(content_bounds);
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
            } => *control_flow = ControlFlow::Exit,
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
