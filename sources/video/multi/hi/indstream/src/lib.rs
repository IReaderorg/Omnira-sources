// SPDX-License-Identifier: GPL-3.0-or-later
//! IndStream global listings. Each network role has an explicit owner.
mod catalogue;
mod choices;
mod playback;

use omnira_regional_video::{Guest, Site};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::http,
    protocol::{BookDetails, BookPage, HostHttpRequest},
};
use serde_json::Value;

type Result<T> = std::result::Result<T, Failure>;
const CATALOG: &str = "https://v3-cinemeta.strem.io";
const SUGGEST: &str = "https://v3.sg.media-imdb.com";

struct IndStream;

impl Site for IndStream {
    const STREAM_SERVICES: bool = true;
    const SUBTITLE_IDS: omnira_regional_video::subtitles::Ids =
        omnira_regional_video::subtitles::Ids::Imdb;
    const ID: &'static str = "org.omnira.hi.indstream";
    const NAME: &'static str = "IndStream";
    const LANG: &'static str = "hi";
    const BASE: &'static str = CATALOG;
    const INFO: &'static str = "Global movie and series catalog with IMDb search. Only selected public direct players, subject to separate approval.";
    const LISTS: &'static [(&'static str, &'static str)] = catalogue::SECTIONS;
    const HTML: bool = true;

    fn origins() -> Vec<String> {
        vec![CATALOG.into(), SUGGEST.into()]
    }

    fn list(section: &str, n: u32) -> Result<BookPage> {
        catalogue::list(section, n)
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        catalogue::search(term, n)
    }

    fn details(path: &str) -> Result<BookDetails> {
        catalogue::Work::parse(path)?.details()
    }

    fn kind(path: &str) -> Result<&'static str> {
        Ok(catalogue::Work::parse(path)?.kind)
    }

    fn episodes(request: &Request) -> Result<Page> {
        choices::index(request)
    }

    fn links(request: &Request, handle: &str, key: &str) -> Result<Page> {
        choices::selected(request, handle, key)
    }
}

omnira_source_sdk::export_extended_source!(Guest<IndStream, 3>);

fn fetch(origin: &'static str, path: &str) -> Result<String> {
    if !path.starts_with('/') || path.starts_with("//") || path.contains(['#','\\'])
        || path.chars().any(char::is_control)
    {
        return Err(Failure::Permission);
    }
    let mut req = HostHttpRequest::get(format!("{origin}{path}"));
    req.allow_redirects = false;
    req.use_cookies = false;
    let res = http::request(&req).map_err(|code| match code.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        "source.authentication" => Failure::Authentication,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.unavailable" => Failure::Unavailable,
        "source.removed" => Failure::Removed,
        "source.region" => Failure::Region,
        "source.stale" => Failure::Stale,
        _ => Failure::Network,
    })?;
    if res.final_url != req.url { return Err(Failure::Permission); }
    if res.headers.iter().any(|(k,v)| k.eq_ignore_ascii_case("cf-mitigated")
        && v.eq_ignore_ascii_case("challenge"))
        || res.body.contains("<title>Just a moment...</title>")
        || res.body.contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    match res.status {
        200 if !res.body.is_empty() && res.body.len() <= 2 * 1024 * 1024 => Ok(res.body),
        200 => Err(Failure::InvalidResponse),
        300..=399 | 403 => Err(Failure::Permission),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

fn text(row: &Value, max: usize) -> Option<&str> {
    row.as_str().map(str::trim).filter(|s| {
        !s.is_empty() && s.len() <= max && *s != "null" && !s.chars().any(char::is_control)
    })
}

fn number(raw: &str) -> Option<u32> {
    let n = raw.parse::<u32>().ok()?;
    (n > 0 && n <= i32::MAX as u32 && n.to_string() == raw).then_some(n)
}

fn numeric(value: &Value) -> Option<u32> {
    if let Some(s) = value.as_str() { return number(s); }
    value.as_u64().filter(|n| (1..=i32::MAX as u64).contains(n)).map(|n| n as u32)
}

fn json(body: &str) -> Result<Value> {
    let root: Value = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    if !root.is_object() { return Err(Failure::InvalidResponse); }
    if !root["error"].is_null() || root.get("success").is_some_and(|v| v != true) {
        return Err(Failure::Unavailable);
    }
    Ok(root)
}
