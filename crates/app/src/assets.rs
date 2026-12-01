use std::borrow::Cow;

use wry::http::{HeaderName, HeaderValue, Request, Response, StatusCode, header::CONTENT_TYPE};

pub const START_PAGE: &str = include_str!("../../../ui/start.html");

const INDEX: &str = include_str!("../../../ui/index.html");
const STYLES: &str = include_str!("../../../ui/styles/app.css");
const SCRIPT: &str = include_str!("../../../ui/scripts/app.js");

const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'none'; base-uri 'none'; form-action 'none'; object-src 'none'; frame-ancestors 'none'";

/// Serve embedded UI assets. Unknown paths get 404; nothing touches the disk.
pub fn handle(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    match request.uri().path() {
        "/" | "/index.html" => {
            respond(StatusCode::OK, "text/html; charset=utf-8", INDEX.as_bytes())
        }
        "/styles/app.css" => respond(StatusCode::OK, "text/css; charset=utf-8", STYLES.as_bytes()),
        "/scripts/app.js" => respond(
            StatusCode::OK,
            "text/javascript; charset=utf-8",
            SCRIPT.as_bytes(),
        ),
        _ => respond(
            StatusCode::NOT_FOUND,
            "text/plain; charset=utf-8",
            b"not found",
        ),
    }
}

fn respond(
    status: StatusCode,
    content_type: &'static str,
    body: &'static [u8],
) -> Response<Cow<'static, [u8]>> {
    let mut response = Response::new(Cow::Borrowed(body));
    *response.status_mut() = status;

    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        HeaderName::from_static("cache-control"),
        HeaderValue::from_static("no-store"),
    );
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );

    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(path: &str) -> Response<Cow<'static, [u8]>> {
        let request = Request::builder()
            .uri(format!("zolt://localhost{path}"))
            .body(Vec::new());
        match request {
            Ok(request) => handle(request),
            Err(error) => panic!("request build failed: {error}"),
        }
    }

    #[test]
    fn index_is_served() {
        let response = get("/");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(CONTENT_TYPE),
            Some(&HeaderValue::from_static("text/html; charset=utf-8"))
        );
        assert!(!response.body().is_empty());
    }

    #[test]
    fn assets_have_csp() {
        let response = get("/scripts/app.js");
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().contains_key("content-security-policy"));
    }

    #[test]
    fn unknown_paths_are_404() {
        assert_eq!(get("/etc/passwd").status(), StatusCode::NOT_FOUND);
    }
}
