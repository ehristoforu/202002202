/// Tab strip above the toolbar.
pub const TAB_STRIP_HEIGHT: f64 = 38.0;
/// Navigation toolbar.
pub const TOOLBAR_HEIGHT: f64 = 76.0;
/// Height of the trusted UI above page content.
pub const CHROME_HEIGHT: f64 = TAB_STRIP_HEIGHT + TOOLBAR_HEIGHT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Page area below the chrome strip. Inputs are clamped so a zero-sized or
/// shrinking window never produces negative bounds for the native webview.
pub fn content_rect(width: f64, height: f64, chrome_height: f64) -> Rect {
    let width = width.max(0.0);
    let height = height.max(0.0);
    let top = chrome_height.max(0.0).min(height);
    Rect::new(0.0, top, width, height - top)
}

/// Trusted UI strip at the top of the window.
pub fn chrome_rect(width: f64, height: f64, chrome_height: f64) -> Rect {
    let width = width.max(0.0);
    let height = height.max(0.0);
    Rect::new(0.0, 0.0, width, chrome_height.max(0.0).min(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_starts_below_chrome() {
        assert_eq!(
            content_rect(1280.0, 800.0, CHROME_HEIGHT),
            Rect::new(0.0, 114.0, 1280.0, 686.0)
        );
    }

    #[test]
    fn chrome_is_clamped_to_window() {
        assert_eq!(
            chrome_rect(800.0, 40.0, CHROME_HEIGHT),
            Rect::new(0.0, 0.0, 800.0, 40.0)
        );
        assert_eq!(
            content_rect(800.0, 40.0, CHROME_HEIGHT),
            Rect::new(0.0, 40.0, 800.0, 0.0)
        );
    }

    #[test]
    fn negative_inputs_are_clamped() {
        assert_eq!(
            content_rect(-5.0, -5.0, -1.0),
            Rect::new(0.0, 0.0, 0.0, 0.0)
        );
    }
}
