#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod ipc;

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
};
use zolt_engine::Surface;

use ipc::IpcCommand;

const INITIAL_WIDTH: f64 = 1280.0;
const INITIAL_HEIGHT: f64 = 800.0;
const MIN_WIDTH: f64 = 640.0;
const MIN_HEIGHT: f64 = 480.0;
const CHROME_HEIGHT: f64 = 76.0;
const UI_URL: &str = "zolt://localhost/";
const MAX_IPC_BYTES: usize = 8 * 1024;
const MAX_ADDRESS_BYTES: usize = 4 * 1024;

#[derive(Debug)]
enum UserEvent {
    Ipc(IpcCommand),
    UiLoaded,
    UrlChanged(String),
    TitleChanged(String),
    LoadStarted,
    LoadFinished,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UiState {
    url: String,
    title: String,
    loading: bool,
    can_go_back: bool,
    can_go_forward: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            url: String::new(),
            title: "Zolt".to_owned(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }
    }
}

struct Browser {
    // Webviews drop before the surface and contexts that own their platform
    // backing.
    ui: WebView,
    content: WebView,
    #[allow(dead_code)] // Keeps the GTK container alive for the webviews.
    surface: Surface,
    #[allow(dead_code)] // Keeps the UI web context alive for the webview.
    ui_context: WebContext,
    #[allow(dead_code)] // Keeps the content web context alive for the webview.
    content_context: WebContext,
    window: Window,
    state: UiState,
    ui_ready: bool,
}

impl Browser {
    fn new(window: Window, proxy: EventLoopProxy<UserEvent>) -> Result<Self, SurfaceError> {
        let surface = Surface::new(&window)?;
        let mut ui_context = WebContext::new(None);
        let mut content_context = WebContext::new(None);
        let (ui_bounds, content_bounds) = bounds(&window);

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

        let nav_proxy = proxy.clone();
        let title_proxy = proxy.clone();
        let load_proxy = proxy;
        let content = surface.build(
            &window,
            WebViewBuilder::new_with_web_context(&mut content_context)
                .with_bounds(content_bounds)
                .with_html(assets::START_PAGE)
                .with_navigation_handler(move |url| {
                    if !is_allowed_content_url(&url) {
                        return false;
                    }
                    let _ = nav_proxy.send_event(UserEvent::UrlChanged(url));
                    true
                })
                .with_document_title_changed_handler(move |title| {
                    let _ = title_proxy.send_event(UserEvent::TitleChanged(title));
                })
                .with_on_page_load_handler(move |event, _| {
                    let event = match event {
                        PageLoadEvent::Started => UserEvent::LoadStarted,
                        PageLoadEvent::Finished => UserEvent::LoadFinished,
                    };
                    let _ = load_proxy.send_event(event);
                })
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .with_permission_handler(|_| PermissionResponse::Deny),
        )?;

        let _ = content.focus();

        Ok(Self {
            ui,
            content,
            surface,
            ui_context,
            content_context,
            window,
            state: UiState::default(),
            ui_ready: false,
        })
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
            UserEvent::UrlChanged(url) => {
                if let Some(url) = display_url(&url) {
                    self.state.url = url.to_owned();
                    self.push_state();
                }
            }
            UserEvent::TitleChanged(title) => self.set_title(title),
            UserEvent::LoadStarted => {
                self.state.loading = true;
                self.push_state();
            }
            UserEvent::LoadFinished => {
                eprintln!("zolt: page loaded");
                self.state.loading = false;
                self.refresh();
            }
        }
    }

    fn handle_command(&mut self, command: IpcCommand) {
        match command {
            IpcCommand::Navigate { input } => {
                if input.len() > MAX_ADDRESS_BYTES {
                    return;
                }
                let Ok(target) = resolve_address(&input) else {
                    return;
                };
                let url = match target {
                    AddressTarget::Url(url) => url,
                    AddressTarget::Search(query) => search_url(&query),
                };

                self.state.loading = true;
                self.state.url = display_url(&url).unwrap_or_default().to_owned();
                if self.content.load_url(&url).is_err() {
                    self.state.loading = false;
                }
                let _ = self.content.focus();
                self.push_state();
            }
            IpcCommand::Back => {
                let _ = self.content.go_back();
                let _ = self.content.focus();
            }
            IpcCommand::Forward => {
                let _ = self.content.go_forward();
                let _ = self.content.focus();
            }
            IpcCommand::Reload => {
                self.state.loading = true;
                if self.content.reload().is_err() {
                    self.state.loading = false;
                }
                self.push_state();
            }
        }
    }

    fn refresh(&mut self) {
        if let Ok(url) = self.content.url()
            && let Some(url) = display_url(&url)
        {
            self.state.url = url.to_owned();
        }
        self.state.can_go_back = self.content.can_go_back().unwrap_or(false);
        self.state.can_go_forward = self.content.can_go_forward().unwrap_or(false);
        self.push_state();
    }

    fn set_title(&mut self, title: String) {
        let title = title.trim();
        self.state.title = if title.is_empty() {
            "Zolt".to_owned()
        } else {
            title.to_owned()
        };

        let window_title = if self.state.title == "Zolt" {
            "Zolt".to_owned()
        } else {
            format!("{} — Zolt", self.state.title)
        };
        self.window.set_title(&window_title);
        self.push_state();
    }

    fn push_state(&self) {
        if !self.ui_ready {
            return;
        }
        let Ok(json) = serde_json::to_string(&self.state) else {
            return;
        };
        let script = format!("window.zolt.update({json});");
        let _ = self.ui.evaluate_script(&script);
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        let logical = size.to_logical::<f64>(self.window.scale_factor());
        let (ui_bounds, content_bounds) = rects(logical.width, logical.height);
        let _ = self.ui.set_bounds(ui_bounds);
        let _ = self.content.set_bounds(content_bounds);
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
        to_wry_rect(chrome_rect(width, height, CHROME_HEIGHT)),
        to_wry_rect(content_rect(width, height, CHROME_HEIGHT)),
    )
}

fn to_wry_rect(rect: LayoutRect) -> Rect {
    Rect {
        position: LogicalPosition::new(rect.x, rect.y).into(),
        // Webview backends dislike zero-sized bounds during a shrinking window.
        size: WryLogicalSize::new(rect.width.max(1.0), rect.height.max(1.0)).into(),
    }
}
