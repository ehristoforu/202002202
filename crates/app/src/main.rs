#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod ipc;
mod profile;
mod settings;

use std::collections::HashMap;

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
    http::Request,
};
use zolt_core::{
    address::{AddressTarget, resolve_address, search_url},
    layout::{Rect as LayoutRect, chrome_rect, content_rect},
    navigation::{display_url, is_allowed_content_url, is_trusted_ui_url},
    tab::{TabId, Tabs},
};
use zolt_engine::Surface;

use ipc::IpcCommand;
use profile::Profile;

const INITIAL_WIDTH: f64 = 1280.0;
const INITIAL_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 640.0;
const MIN_HEIGHT: f64 = 480.0;
const UI_URL: &str = "zolt://localhost/";
const MAX_IPC_BYTES: usize = 8 * 1024;
const MAX_ADDRESS_BYTES: usize = 4 * 1024;
const MAX_SESSION_TABS: usize = 50;

#[derive(Debug)]
enum UserEvent {
    Ipc(IpcCommand),
    UiLoaded,
    UrlChanged { tab: TabId, url: String },
    TitleChanged { tab: TabId, title: String },
    LoadStarted { tab: TabId },
    LoadFinished { tab: TabId },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TabView {
    id: TabId,
    title: String,
    url: String,
    loading: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct UiState {
    url: String,
    title: String,
    loading: bool,
    can_go_back: bool,
    can_go_forward: bool,
    tabs: Vec<TabView>,
    active_id: Option<TabId>,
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
    ui_ready: bool,
}

impl Browser {
    fn new(window: Window, proxy: EventLoopProxy<UserEvent>) -> Result<Self, SurfaceError> {
        let profile = Profile::open();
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
            ui_ready: false,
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

            for (id, url) in items {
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
            .with_permission_handler(|_| PermissionResponse::Deny);

        let builder = if url.is_empty() {
            builder.with_html(assets::START_PAGE)
        } else {
            builder.with_url(url)
        };

        let view = self.surface.build(&self.window, builder)?;
        self.views.insert(id, view);
        Ok(())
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
                self.update_window_title();
                self.push_state();
                self.save_session();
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
        let url = match target {
            AddressTarget::Url(url) => url,
            AddressTarget::Search(query) => search_url(&query, self.profile.settings.search_engine),
        };

        if let Some(meta) = self.tabs.get_mut(id) {
            meta.loading = true;
            meta.url = display_url(&url).unwrap_or_default().to_owned();
        }
        if let Some(view) = self.views.get(&id) {
            if view.load_url(&url).is_err()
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
        let id = self.tabs.add("", "New Tab");
        if let Err(error) = self.create_view(id, "") {
            eprintln!("zolt: failed to create tab: {error}");
            self.tabs.close(id);
            return;
        }
        self.show_active();
        self.push_state();
        self.save_session();
    }

    fn close_tab(&mut self, id: TabId) {
        if !self.tabs.close(id) {
            return;
        }
        self.views.remove(&id);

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
        self.show_active();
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
        UiState {
            url: active.map(|tab| tab.url.clone()).unwrap_or_default(),
            title: active
                .map(|tab| tab.title.clone())
                .unwrap_or_else(|| "Zolt".to_owned()),
            loading: active.map(|tab| tab.loading).unwrap_or(false),
            can_go_back: active.map(|tab| tab.can_go_back).unwrap_or(false),
            can_go_forward: active.map(|tab| tab.can_go_forward).unwrap_or(false),
            tabs: self
                .tabs
                .iter()
                .map(|tab| TabView {
                    id: tab.id,
                    title: tab.title.clone(),
                    url: tab.url.clone(),
                    loading: tab.loading,
                })
                .collect(),
            active_id: self.tabs.active(),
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

    fn save_session(&self) {
        if self.profile.settings.restore_session {
            self.profile.save_session(&self.tabs.session());
        }
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        let logical = size.to_logical::<f64>(self.window.scale_factor());
        let (ui_bounds, content_bounds) = rects(logical.width, logical.height);
        let _ = self.ui.set_bounds(ui_bounds);
        for view in self.views.values() {
            let _ = view.set_bounds(content_bounds);
        }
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
        *control_flow = ControlFlow::Wait;

        match event {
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
    rects(size.width, size.height)
}

fn rects(width: f64, height: f64) -> (Rect, Rect) {
    (
        to_wry_rect(chrome_rect(width, height, zolt_core::layout::CHROME_HEIGHT)),
        to_wry_rect(content_rect(
            width,
            height,
            zolt_core::layout::CHROME_HEIGHT,
        )),
    )
}

fn to_wry_rect(rect: LayoutRect) -> Rect {
    Rect {
        position: LogicalPosition::new(rect.x, rect.y).into(),
        // Webview backends dislike zero-sized bounds during a shrinking window.
        size: WryLogicalSize::new(rect.width.max(1.0), rect.height.max(1.0)).into(),
    }
}
