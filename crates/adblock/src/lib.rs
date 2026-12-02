//! Small, dependency-free tracker domain list plus tracking-parameter
//! cleanup. This blocks top-level navigations only; subresource blocking needs
//! engine content filters and is not claimed by this crate.

use url::Url;

/// Hosts and their subdomains treated as trackers.
const TRACKER_DOMAINS: &[&str] = &[
    "2mdn.net",
    "33across.com",
    "adnxs.com",
    "adsrvr.org",
    "adservice.google.com",
    "amazon-adsystem.com",
    "amplitude.com",
    "app-measurement.com",
    "bidswitch.net",
    "casalemedia.com",
    "clarity.ms",
    "criteo.com",
    "criteo.net",
    "doubleclick.net",
    "facebook.net",
    "fullstory.com",
    "google-analytics.com",
    "googleadservices.com",
    "googlesyndication.com",
    "googletagmanager.com",
    "googletagservices.com",
    "hotjar.com",
    "moatads.com",
    "mouseflow.com",
    "mixpanel.com",
    "openx.net",
    "outbrain.com",
    "pubmatic.com",
    "quantserve.com",
    "rubiconproject.com",
    "scorecardresearch.com",
    "segment.io",
    "taboola.com",
];

/// Conservative cosmetic selectors injected only when tracker blocking is on.
/// Network-level subresource blocking is not available through the system
/// webview API used here.
pub const COSMETIC_CSS: &str = "\
.adsbygoogle,\
.ad-banner,\
.ad-slot,\
.advertisement,\
.sponsored-content,\
[id^=\"google_ads_iframe\"],\
[data-ad-slot],\
[aria-label=\"Advertisement\"]\
{display:none!important}\
";

const TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gbraid", "gclid", "igshid", "mc_cid", "mc_eid", "msclkid", "wbraid", "yclid",
];

pub fn is_tracker(url: &str) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    TRACKER_DOMAINS
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

/// Remove known click and campaign identifiers while keeping the fragment and
/// every other query parameter intact. Unparseable URLs pass through.
pub fn strip_tracking_params(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_owned();
    };
    if parsed.query().is_none() {
        return url.to_owned();
    }

    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(key, _)| !is_tracking_param(key))
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();

    if kept.len() == parsed.query_pairs().count() {
        return url.to_owned();
    }

    parsed.query_pairs_mut().clear().extend_pairs(kept);
    parsed.to_string()
}

fn is_tracking_param(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.starts_with("utm_") || TRACKING_PARAMS.contains(&key.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracker_hosts_and_subdomains_match() {
        assert!(is_tracker("https://doubleclick.net/pixel"));
        assert!(is_tracker("https://stats.google-analytics.com/collect"));
        assert!(!is_tracker("https://example.com/?ref=doubleclick.net"));
    }

    #[test]
    fn tracking_params_are_removed() {
        let cleaned = strip_tracking_params(
            "https://example.com/page?id=7&utm_source=x&gclid=abc&q=rust#top",
        );
        assert_eq!(cleaned, "https://example.com/page?id=7&q=rust#top");
    }

    #[test]
    fn ordinary_urls_stay_identical() {
        let url = "https://example.com/page?id=7#top";
        assert_eq!(strip_tracking_params(url), url);
    }
}
