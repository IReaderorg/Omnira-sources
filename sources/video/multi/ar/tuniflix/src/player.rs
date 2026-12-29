// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic, sites::{self, routes::Service}};
use omnira_regional_video::web::{self, Result, Row, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};
use std::collections::BTreeSet;

fn coordinate(prefix: &str) -> Result<(u32, u32)> {
    let (season, episode) = prefix.strip_prefix('e').and_then(|s| s.split_once('-'))
        .ok_or(Failure::Permission)?;
    let s = arabic::digits(season).ok_or(Failure::Permission)?;
    let n = arabic::digits(episode).ok_or(Failure::Permission)?;
    if format!("e{s}-{n}") != prefix { return Err(Failure::Permission); }
    Ok((s, n))
}

fn visible_frames(body: &str) -> Result<Vec<Row>> {
    let selector = format!("iframe:not([srcdoc]):not([data-premium]){}", arabic::PUBLIC);
    let mut choices = vec![];
    for row in web::rows(body, &selector, &[("", "src"), ("", "data-src"), ("", "title")], 64)? {
        let src = web::field(&row, 0).filter(|v| *v != "about:blank");
        let lazy = web::field(&row, 1);
        if src.is_some() && lazy.is_some() && src != lazy { continue; }
        let Some(value) = src.or(lazy) else { continue };
        if value.contains(['?', '#', '\\', '@']) || value.contains("id=") || arabic::blocked(value) {
            continue;
        }
        let label = web::field(&row, 2);
        if label.is_some_and(arabic::blocked) { continue; }
        let url = if value.starts_with("//") { format!("https:{value}") }
            else { value.to_owned() };
        choices.push(vec![Some(url), label.map(str::to_owned)]);
    }
    Ok(choices)
}

fn candidates(body: &str, files: &mut Vec<Row>) -> Result<BTreeSet<String>> {
    let mut nested = BTreeSet::new();
    for row in visible_frames(body)? {
        let Some(value) = web::field(&row, 0) else { continue };
        if let Some(url) = arabic::url(value) {
            let Some(path) = web::path::<Registration>(&url) else { continue };
            if path.split('/').any(|s| matches!(s, "trembed" | "trid")) {
                nested.insert(url);
            }
        } else if value.starts_with("https://")
            && !value.starts_with(&format!("{}/", Registration::BASE))
        {
            files.push(row);
        }
    }
    Ok(nested)
}

pub(super) fn open(req: &Request, edition: Edition<'_>, key: &str) -> Result<Page> {
    if req.extraction()?.1.is_some() { return Err(Failure::Permission); }
    let (tag, path) = key.split_once('/').ok_or(Failure::Permission)?;
    let path = arabic::expand(path)?;
    let expected = match (edition.work_kind, tag) {
        ("movie", "film") if Registration::kind(&path)? == "movie" => None,
        ("series", code) => Some(coordinate(code)?),
        _ => return Err(Failure::Permission),
    };
    let url = arabic::url(&path).ok_or(Failure::Permission)?;
    let html = web::fetch::<Registration>(&url)?;
    for row in web::rows(&html, "h1.Title, .Tags a", &[("", "")], 64)? {
        let Some(text) = web::field(&row, 0) else { continue };
        if arabic::blocked(text) { return Err(Failure::Permission); }
        if let Some((s, n)) = expected {
            arabic::compatible(Some(n), arabic::episode(text))?;
            arabic::compatible(Some(s), arabic::season(text))?;
        }
    }
    if !web::rows(&html, ".SeasonBx", &[("", "id")], 32)?.is_empty() {
        return Err(Failure::Stale);
    }

    let mut files = vec![];
    let nested = candidates(&html, &mut files)?;
    // One explicitly linked, same-site wrapper at most. Never turn a
    // fragment, smart-player id or third-party frame into a request.
    if nested.len() == 1 && let Some(link) = nested.first() && link != &url {
        let body = web::fetch::<Registration>(link)?;
        let _ = candidates(&body, &mut files)?;
    }
    sites::choose(req, edition, &url, files, &[Service::Vidoza, Service::Videzz])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_inferred_first_season_or_compound_episode() {
        assert_eq!(coordinate("e2-19"), Ok((2, 19)));
        for raw in ["e0-19", "e2-0", "e2-19-20", "e2-19.5", "e2-019"] {
            assert!(coordinate(raw).is_err());
        }
    }
}
