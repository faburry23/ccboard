//! Who may talk to the server: the token, the browser's Origin, and the Tailscale login
//! when a request came through `tailscale serve`.

use axum::http::HeaderMap;

/// The header `tailscale serve` adds with the visitor's login.
pub const LOGIN_HEADER: &str = "tailscale-user-login";

/// The two strings are equal, compared in constant time.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A browser's Origin must name the host the page was served from (the forwarded host,
/// else Host). No Origin (not a browser) passes.
pub fn origin_ok(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let host = ["x-forwarded-host", "host"]
        .iter()
        .find_map(|h| headers.get(*h).and_then(|v| v.to_str().ok()))
        .unwrap_or("");
    let netloc = origin
        .split_once("://")
        .map_or(origin, |(_, rest)| rest)
        .trim_end_matches('/');
    netloc.eq_ignore_ascii_case(host)
}

/// Why a request is refused, or `None` to let it through. Requests from this machine
/// (no proxy headers) pass. A proxied request without a login is refused (fail closed);
/// with `allow` set, only those logins pass.
pub fn refuse(headers: &HeaderMap, allow: &[String]) -> Option<String> {
    let login = headers.get(LOGIN_HEADER).and_then(|v| v.to_str().ok());
    match login {
        None if headers.contains_key("x-forwarded-for") => {
            Some("ccboard: proxied request without a Tailscale identity\n".into())
        }
        Some(login) if !allow.is_empty() && !allow.iter().any(|a| a == login) => {
            Some(format!("ccboard: {login} is not allowed here\n"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, v.parse().unwrap());
        }
        h
    }

    #[test]
    fn origin_rules() {
        assert!(
            origin_ok(&headers(&[("host", "127.0.0.1:5000")])),
            "no Origin: not a browser"
        );
        assert!(origin_ok(&headers(&[
            ("host", "127.0.0.1:5000"),
            ("origin", "http://127.0.0.1:5000")
        ])));
        assert!(!origin_ok(&headers(&[
            ("host", "127.0.0.1:5000"),
            ("origin", "https://evil.example")
        ])));
        let proxied = [
            ("host", "127.0.0.1:5000"),
            ("x-forwarded-host", "mac.tail.ts.net"),
            ("origin", "https://mac.tail.ts.net"),
        ];
        assert!(origin_ok(&headers(&proxied)));
    }

    #[test]
    fn login_rules() {
        assert_eq!(refuse(&headers(&[]), &[]), None, "this machine");
        assert!(
            refuse(&headers(&[("x-forwarded-for", "100.1.2.3")]), &[]).is_some(),
            "proxied without a login"
        );
        let me = [
            ("x-forwarded-for", "100.1.2.3"),
            ("tailscale-user-login", "me@example.com"),
        ];
        assert_eq!(refuse(&headers(&me), &[]), None);
        assert_eq!(refuse(&headers(&me), &["me@example.com".into()]), None);
        assert!(refuse(&headers(&me), &["you@example.com".into()]).is_some());
    }

    #[test]
    fn tokens_compare() {
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
    }
}
