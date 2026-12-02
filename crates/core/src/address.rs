use std::fmt;

use serde::{Deserialize, Serialize};
use url::{Url, form_urlencoded};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchEngine {
    #[default]
    DuckDuckGo,
    Google,
    Bing,
    Brave,
}

impl SearchEngine {
    pub fn base_url(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Google => "https://www.google.com/search",
            Self::Bing => "https://www.bing.com/search",
            Self::Brave => "https://search.brave.com/search",
        }
    }

    pub fn endpoint(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "https://duckduckgo.com/?q=",
            Self::Google => "https://www.google.com/search?q=",
            Self::Bing => "https://www.bing.com/search?q=",
            Self::Brave => "https://search.brave.com/search?q=",
        }
    }
}

/// Schemes the address bar may navigate to. `javascript:`, `data:` and
/// `file:` are deliberately excluded from typed input.
const ALLOWED_SCHEMES: [&str; 4] = ["http", "https", "about", "zolt"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressTarget {
    Url(String),
    Search(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressError {
    Empty,
    InvalidUrl,
    UnsupportedScheme,
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("empty address"),
            Self::InvalidUrl => f.write_str("invalid URL"),
            Self::UnsupportedScheme => f.write_str("unsupported URL scheme"),
        }
    }
}

impl std::error::Error for AddressError {}

/// Turn address-bar text into either a navigable URL or a search query.
pub fn resolve_address(input: &str) -> Result<AddressTarget, AddressError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(AddressError::Empty);
    }

    if input.chars().any(char::is_whitespace) {
        return Ok(AddressTarget::Search(input.to_owned()));
    }

    if let Some(scheme) = scheme_of(input) {
        let scheme = scheme.to_ascii_lowercase();
        if ALLOWED_SCHEMES.contains(&scheme.as_str()) {
            let url = Url::parse(input).map_err(|_| AddressError::InvalidUrl)?;
            return Ok(AddressTarget::Url(url.to_string()));
        }
        // `localhost:8080` and `example.com:8080` parse as schemes but are
        // hosts. Anything else is a scheme we refuse to open.
        if !looks_like_host(input) {
            return Err(AddressError::UnsupportedScheme);
        }
    }

    if looks_like_host(input) {
        let url = Url::parse(&format!("https://{input}")).map_err(|_| AddressError::InvalidUrl)?;
        if url.host_str().is_none() {
            return Err(AddressError::InvalidUrl);
        }
        return Ok(AddressTarget::Url(url.to_string()));
    }

    Ok(AddressTarget::Search(input.to_owned()))
}

/// Percent-encode a query for the configured search endpoint.
pub fn search_url(query: &str, engine: SearchEngine) -> String {
    let encoded: String = form_urlencoded::byte_serialize(query.as_bytes()).collect();
    format!("{}{encoded}", engine.endpoint())
}

fn scheme_of(input: &str) -> Option<&str> {
    let colon = input.find(':')?;
    let scheme = &input[..colon];
    let mut chars = scheme.chars();
    if !chars.next()?.is_ascii_alphabetic() {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return None;
    }
    Some(scheme)
}

fn looks_like_host(input: &str) -> bool {
    let host = input.split(['/', '?', '#']).next().unwrap_or(input);
    let host = host.rsplit('@').next().unwrap_or(host);

    if host.starts_with('[') {
        return true;
    }
    let host = host.split(':').next().unwrap_or(host);
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    host.contains('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(input: &str) -> String {
        match resolve_address(input) {
            Ok(AddressTarget::Url(url)) => url,
            other => panic!("expected URL for {input:?}, got {other:?}"),
        }
    }

    fn search(input: &str) -> String {
        match resolve_address(input) {
            Ok(AddressTarget::Search(query)) => query,
            other => panic!("expected search for {input:?}, got {other:?}"),
        }
    }

    #[test]
    fn bare_domain_uses_https() {
        assert_eq!(url("example.com"), "https://example.com/");
    }

    #[test]
    fn explicit_scheme_is_kept() {
        assert_eq!(url("http://example.com/a?b=1"), "http://example.com/a?b=1");
        assert_eq!(url("about:blank"), "about:blank");
    }

    #[test]
    fn localhost_with_port_is_a_host() {
        assert_eq!(url("localhost:3000"), "https://localhost:3000/");
    }

    #[test]
    fn whitespace_becomes_search() {
        assert_eq!(search("rust browser"), "rust browser");
    }

    #[test]
    fn bare_word_becomes_search() {
        assert_eq!(search("rust"), "rust");
    }

    #[test]
    fn dangerous_scheme_is_rejected() {
        assert_eq!(
            resolve_address("javascript:alert(1)"),
            Err(AddressError::UnsupportedScheme)
        );
        assert_eq!(
            resolve_address("data:text/html,hello"),
            Err(AddressError::UnsupportedScheme)
        );
    }

    #[test]
    fn empty_input_is_rejected() {
        assert_eq!(resolve_address("   "), Err(AddressError::Empty));
    }

    #[test]
    fn search_query_is_encoded() {
        assert_eq!(
            search_url("a b&c", SearchEngine::DuckDuckGo),
            "https://duckduckgo.com/?q=a+b%26c"
        );
    }

    #[test]
    fn every_engine_uses_its_endpoint() {
        assert_eq!(
            search_url("zolt", SearchEngine::Google),
            "https://www.google.com/search?q=zolt"
        );
        assert_eq!(
            search_url("zolt", SearchEngine::Bing),
            "https://www.bing.com/search?q=zolt"
        );
        assert_eq!(
            search_url("zolt", SearchEngine::Brave),
            "https://search.brave.com/search?q=zolt"
        );
    }
}
