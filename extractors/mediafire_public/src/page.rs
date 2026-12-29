// SPDX-License-Identifier: Apache-2.0
//! Read a single fixed-origin public page under this extractor's grant.
//! A different site, service or CDN always needs the reader's own decision.
use omnira_regional_video::web::Result;
use omnira_source_sdk::{
    capabilities::Failure,
    host::http,
    protocol::{HostHttpRequest, HostHttpResponse},
};

pub fn request_page(origin: &str, url: &str) -> Result<String> {
    let route = url
        .strip_prefix(origin)
        .and_then(|u| u.strip_prefix('/'))
        .ok_or(Failure::Permission)?;
    if route.is_empty()
        || route.len() > 256
        || route.contains(['?', '#', '%', '\\'])
        || route.trim_end_matches('/').split('/').any(|s| {
            s.is_empty()
                || matches!(s, "." | "..")
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    {
        return Err(Failure::Permission);
    }
    get_text(origin, url)
}

/// Only for URLs already constructed by the catalog or checked by request_page.
pub(crate) fn get_text(origin: &str, url: &str) -> Result<String> {
    content(response(origin, url)?)
}

/// Do not follow the server's next location. Unless this service has a
/// dedicated, reviewed handoff, content() refuses every redirect.
pub(crate) fn response(origin: &str, url: &str) -> Result<HostHttpResponse> {
    url.strip_prefix(origin)
        .and_then(|v| v.strip_prefix('/'))
        .filter(|v| {
            !v.starts_with('/')
                && v.len() <= 1024
                && !v.contains(['#', '\\'])
                && !v.chars().any(char::is_control)
        })
        .ok_or(Failure::Permission)?;
    let mut request = HostHttpRequest::get(url);
    request.allow_redirects = false;
    request.use_cookies = false;
    let reply = http::request(&request).map_err(|code| match code.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        "source.subscription" => Failure::Subscription,
        "source.region" => Failure::Region,
        "source.rate_limited" => Failure::RateLimited,
        "source.removed" => Failure::Removed,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.unavailable" => Failure::Unavailable,
        "source.stale" => Failure::Stale,
        _ => Failure::Network,
    })?;
    if reply.final_url != url {
        return Err(Failure::Permission);
    }
    if reply
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || reply.body.contains("<title>Just a moment...</title>")
        || reply.body.contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    Ok(reply)
}

pub(crate) fn content(reply: HostHttpResponse) -> Result<String> {
    match reply.status {
        200 if (1..=2 * 1024 * 1024).contains(&reply.body.len()) => Ok(reply.body),
        200 => Err(Failure::InvalidResponse),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        300..=399 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}
