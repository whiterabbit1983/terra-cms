//! Only for immutable, already verified public resources. Never compress dynamic secrets.
use super::*;
use axum::http::HeaderMap;
use flate2::{Compression, write::GzEncoder};
use std::io::Write;

struct Variant {
    body: Bytes,
    etag: String,
}
impl Variant {
    fn new(body: Bytes) -> Self {
        Self {
            etag: format!("\"{}\"", core::hash(&body)),
            body,
        }
    }
}
pub(super) struct Asset {
    mime: String,
    identity: Variant,
    gzip: Option<Variant>,
}
fn quality(s: &str) -> Option<u16> {
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    if frac.len() > 3 || !frac.bytes().all(|n| n.is_ascii_digit()) {
        return None;
    }
    match whole {
        "0" => format!("{frac:0<3}").parse().ok(),
        "1" if frac.bytes().all(|n| n == b'0') => Some(1000),
        _ => None,
    }
}
fn preferences(headers: &HeaderMap) -> (u16, u16) {
    let (mut gzip, mut identity, mut star) = (None, None, None);
    for line in headers.get_all("accept-encoding") {
        for item in line.to_str().unwrap_or("").split(',') {
            let (name, q) = if let Some((name, param)) = item.split_once(';') {
                let weight = param
                    .trim()
                    .split_once('=')
                    .filter(|(k, _)| k.eq_ignore_ascii_case("q"))
                    .and_then(|(_, v)| quality(v))
                    .unwrap_or(0);
                (name.trim(), weight)
            } else {
                (item.trim(), 1000)
            };
            let target = if name.eq_ignore_ascii_case("gzip") {
                &mut gzip
            } else if name.eq_ignore_ascii_case("identity") {
                &mut identity
            } else if name == "*" {
                &mut star
            } else {
                continue;
            };
            *target = Some(target.map_or(q, |old: u16| old.min(q)));
        }
    }
    let gz = gzip.or(star).unwrap_or(0);
    (gz, identity.unwrap_or(if star == Some(0) { 0 } else { 1 }))
}
impl Asset {
    pub(super) fn prepare(mime: String, body: Bytes, budget: &mut usize) -> Result<Self> {
        let mut gzip = None;
        if *budget > 0
            && (1024..=4 * 1024 * 1024).contains(&body.len())
            && (mime.starts_with("text/")
                || mime.starts_with("application/json")
                || mime == "image/svg+xml")
        {
            let mut writer = GzEncoder::new(Vec::new(), Compression::fast());
            writer.write_all(&body)?;
            let compressed = writer.finish()?;
            if compressed.len() <= *budget && compressed.len() * 10 < body.len() * 9 {
                *budget -= compressed.len();
                gzip = Some(Variant::new(compressed.into_boxed_slice().into()));
            }
        }
        Ok(Self {
            mime,
            identity: Variant::new(body),
            gzip,
        })
    }
    pub(super) fn respond(&self, h: &HeaderMap) -> Response {
        let (gz, plain) = preferences(h);
        let encoded = self.gzip.as_ref().filter(|_| gz > 0 && gz >= plain);
        if encoded.is_none() && plain == 0 {
            return (StatusCode::NOT_ACCEPTABLE, [("vary", "Accept-Encoding")]).into_response();
        }
        let selected = encoded.unwrap_or(&self.identity);
        let matches = h.get_all("if-none-match").iter().any(|v| {
            v.to_str()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .any(|s| s == "*" || s.strip_prefix("W/").unwrap_or(s) == selected.etag)
        });
        let headers = [
            ("content-type", self.mime.as_str()),
            ("vary", "Accept-Encoding"),
            ("cache-control", "public, no-cache"),
            ("etag", &selected.etag),
            ("x-content-type-options", "nosniff"),
            ("referrer-policy", "no-referrer"),
            (
                "content-security-policy",
                "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
            ),
        ];
        if matches {
            return (StatusCode::NOT_MODIFIED, headers).into_response();
        }
        let mut response = (headers, selected.body.clone()).into_response();
        if encoded.is_some() {
            response
                .headers_mut()
                .insert("content-encoding", "gzip".parse().unwrap());
        }
        response
    }
}
