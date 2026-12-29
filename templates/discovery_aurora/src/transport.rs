// SPDX-License-Identifier: GPL-3.0-or-later
use europe_video::{Fail, Result};
use omnira_source_sdk::{capabilities::HTTP_V2, host::request::Request};

pub(super) fn catalog(url: &str) -> Result<String> {
    // A host enabling HTTP v2 rejects v1 imports. Never retry a failed v2
    // request through the legacy path, including a denied or challenged read.
    if HTTP_V2.supported() {
        send(&Request::get(url), 2 * 1024 * 1024)
    } else {
        europe_video::get(url)
    }
}

/// Publication bounds belong to this exact catalog response. The playback
/// exchange never returns its headers to the listing or date parser.
pub(super) fn timed(url: &str) -> Result<(String, europe_video::publication::ResponseTime)> {
    if !HTTP_V2.supported() {
        return europe_video::get_timed(url);
    }
    let reply = response(&Request::get(url), 2 * 1024 * 1024)?;
    let time = europe_video::publication::ResponseTime::from_response(&reply);
    Ok((reply.body, time))
}

pub(super) fn send(request: &Request, limit: usize) -> Result<String> {
    response(request, limit).map(|reply| reply.body)
}

fn response(
    request: &Request,
    limit: usize,
) -> Result<omnira_source_sdk::protocol::HostHttpResponse> {
    let reply = request.send_text().map_err(|error| match error.as_str() {
        "source.authentication" => Fail::Authentication,
        "source.verification" => Fail::Verification,
        "source.rate_limited" => Fail::RateLimited,
        "source.permission" => Fail::Permission,
        "source.invalid_response" | "source.limit" => Fail::InvalidResponse,
        "source.removed" => Fail::Removed,
        "source.stale" => Fail::Stale,
        "source.unavailable" => Fail::Unavailable,
        "source.region" => Fail::Region,
        "source.subscription" => Fail::Subscription,
        "source.expired" => Fail::Expired,
        "source.unsupported" => Fail::Unsupported,
        _ => Fail::Network,
    })?;
    // HTTP v2 redacts the query from final_url. This guest never follows
    // redirects, so the complete origin and path must still match exactly.
    if request.allow_redirects
        || reply.final_url != request.url.split('?').next().unwrap_or_default()
    {
        return Err(Fail::Permission);
    }
    match reply.status {
        200 if reply.body.len() <= limit => Ok(reply),
        200 => Err(Fail::InvalidResponse),
        401 => Err(Fail::Authentication),
        402 => Err(Fail::Subscription),
        300..=399 | 403 => Err(Fail::Permission),
        404 | 410 => Err(Fail::Removed),
        429 => Err(Fail::RateLimited),
        451 => Err(Fail::Region),
        _ => Err(Fail::Unavailable),
    }
}
