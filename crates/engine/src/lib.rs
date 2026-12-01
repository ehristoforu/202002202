//! Platform surface for the system webview.
//!
//! Windows creates child webviews directly inside the Tao window. Linux packs
//! a `gtk::Fixed` into Tao's default vertical box and creates every webview
//! there, which works on X11 and Wayland. The surface owns the GTK container,
//! so it must outlive every webview built from it.

use std::fmt;

use tao::window::Window;
use wry::{WebView, WebViewBuilder};

#[derive(Debug)]
pub enum SurfaceError {
    MissingGtkContainer,
    WebView(wry::Error),
}

impl fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingGtkContainer => f.write_str("window has no GTK container"),
            Self::WebView(error) => write!(f, "webview error: {error}"),
        }
    }
}

impl std::error::Error for SurfaceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::MissingGtkContainer => None,
            Self::WebView(error) => Some(error),
        }
    }
}

impl From<wry::Error> for SurfaceError {
    fn from(error: wry::Error) -> Self {
        Self::WebView(error)
    }
}

pub struct Surface {
    #[cfg(target_os = "linux")]
    fixed: gtk::Fixed,
}

impl Surface {
    pub fn new(window: &Window) -> Result<Self, SurfaceError> {
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::*;
            use tao::platform::unix::WindowExtUnix;

            let vbox = window
                .default_vbox()
                .ok_or(SurfaceError::MissingGtkContainer)?;
            let fixed = gtk::Fixed::new();
            vbox.pack_start(&fixed, true, true, 0);
            fixed.show_all();
            Ok(Self { fixed })
        }

        #[cfg(not(target_os = "linux"))]
        {
            let _ = window;
            Ok(Self {})
        }
    }

    pub fn build<'a>(
        &'a self,
        window: &'a Window,
        builder: WebViewBuilder<'a>,
    ) -> Result<WebView, SurfaceError> {
        #[cfg(target_os = "linux")]
        {
            use wry::WebViewBuilderExtUnix;

            let _ = window;
            Ok(builder.build_gtk(&self.fixed)?)
        }

        #[cfg(not(target_os = "linux"))]
        {
            let _ = self;
            Ok(builder.build_as_child(window)?)
        }
    }
}
