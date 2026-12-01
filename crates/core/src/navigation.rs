/// Navigation policy shared by the app and its tests.
///
/// Website content may only navigate to ordinary web URLs. The trusted UI is
/// restricted to the embedded `zolt://` origin. The Windows port of wry maps
/// custom protocols to `http://<scheme>.localhost`, so both forms are accepted
/// for the UI.
pub fn is_allowed_content_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower == "about:blank"
}

pub fn is_trusted_ui_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower == "zolt://localhost"
        || lower.starts_with("zolt://localhost/")
        || lower == "http://zolt.localhost"
        || lower.starts_with("http://zolt.localhost/")
}

/// Address-bar text for a loaded page. Internal documents such as the
/// `with_html` start page are not shown.
pub fn display_url(url: &str) -> Option<&str> {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(url)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_allows_web_and_blank() {
        assert!(is_allowed_content_url("https://example.com/"));
        assert!(is_allowed_content_url("http://example.com/"));
        assert!(is_allowed_content_url("about:blank"));
    }

    #[test]
    fn content_rejects_privileged_schemes() {
        assert!(!is_allowed_content_url("zolt://localhost/"));
        assert!(!is_allowed_content_url("file:///etc/passwd"));
        assert!(!is_allowed_content_url("javascript:alert(1)"));
        assert!(!is_allowed_content_url("data:text/html,hello"));
    }

    #[test]
    fn ui_accepts_both_platform_origins() {
        assert!(is_trusted_ui_url("zolt://localhost/"));
        assert!(is_trusted_ui_url("zolt://localhost/styles/app.css"));
        assert!(is_trusted_ui_url("http://zolt.localhost/scripts/app.js"));
    }

    #[test]
    fn ui_rejects_remote_pages() {
        assert!(!is_trusted_ui_url("https://example.com/"));
        assert!(!is_trusted_ui_url("zolt://evil/"));
    }

    #[test]
    fn only_web_urls_are_displayed() {
        assert_eq!(
            display_url("https://example.com/a"),
            Some("https://example.com/a")
        );
        assert_eq!(display_url("about:blank"), None);
    }
}
