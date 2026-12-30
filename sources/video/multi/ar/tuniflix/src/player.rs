// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic, coordinates::Selected, sites};
use omnira_regional_video::{
    episode,
    web::{self, Result, Row, Web, steps},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};
use std::collections::{BTreeSet, VecDeque};

fn visible_frames(body: &str) -> Result<Vec<Row>> {
    let selector = format!(
        "iframe:not([srcdoc]):not([data-premium]):not([data-signed]):not([data-auth]):not([data-token]):not([data-expiry]):not([data-expires]):not([data-locked]):not([data-referrer]):not([data-protected]):not([aria-hidden=true]):not([disabled]){}",
        arabic::PUBLIC
    );
    let mut choices = vec![];
    for row in web::rows(
        body,
        &selector,
        &[("", "src"), ("", "data-src"), ("", "title")],
        64,
    )? {
        let src = web::field(&row, 0).filter(|v| *v != "about:blank");
        let lazy = web::field(&row, 1);
        if src.is_some() && lazy.is_some() && src != lazy {
            continue;
        }
        let Some(value) = src.or(lazy) else { continue };
        if value.contains(['?', '#', '\\', '@']) || value.contains("id=") || arabic::blocked(value)
        {
            continue;
        }
        let label = web::field(&row, 2);
        if label.is_some_and(arabic::blocked) {
            continue;
        }
        let url = if value.starts_with("//") {
            format!("https:{value}")
        } else {
            value.to_owned()
        };
        choices.push(vec![Some(url), label.map(str::to_owned)]);
    }
    Ok(choices)
}

// The step broker accepts only a canonical ASCII route. Keep localized
// titles on the existing compact-key path when that cannot round-trip.
pub(super) fn landing(target: &str) -> Option<String> {
    let (_, key) = target.split_once('/')?;
    let path = arabic::expand(key).ok()?;
    web::route(&path).ok()?;
    Some(path)
}

pub(super) fn wrapper(path: &str) -> bool {
    let Some((kind, slug)) = path.trim_end_matches('/').split_once('/') else {
        return false;
    };
    matches!(kind, "trembed" | "trid")
        && !slug.contains('/')
        && !slug.is_empty()
        && web::route(path).is_ok()
        && !arabic::blocked(slug)
        && !matches!(
            slug.to_ascii_lowercase().as_str(),
            "verify" | "delete" | "subscribe" | "checkout" | "update" | "members"
        )
}

fn collect(choice: &Selected, html: &str, files: &mut Vec<Row>) -> Result<Vec<String>> {
    for row in web::rows(html, "h1.Title, .Tags a", &[("", "")], 64)? {
        if let Some(text) = web::field(&row, 0) {
            choice.confirm(text)?;
        }
    }
    if !web::rows(html, ".SeasonBx", &[("", "id")], 32)?.is_empty() {
        return Err(Failure::Stale);
    }
    let mut nested = Vec::new();
    for row in visible_frames(html)? {
        let Some(value) = web::field(&row, 0) else {
            continue;
        };
        let label = web::field(&row, 1).unwrap_or_default();
        if choice.confirm(label).is_err() {
            continue;
        }
        if let Some((s, e)) = choice.episode
            && !episode::agrees((Some(s), Some(e)), &[label, episode::filename(value)])
        {
            continue;
        }
        if let Some(url) = arabic::url(value) {
            if let Some(path) = web::path::<Registration>(&url)
                && wrapper(path)
                && !nested.iter().any(|p| p == path)
            {
                nested.push(path.to_owned());
            }
        } else if value.starts_with("https://")
            && !value.starts_with(&format!("{}/", Registration::BASE))
            && files.len() < 128
        {
            files.push(row);
        }
    }
    Ok(nested)
}

pub(super) fn open(req: &Request, edition: Edition<'_>, key: &str) -> Result<Page> {
    select(req, edition, key, None)
}

pub(super) fn stepped(
    req: &Request,
    edition: Edition<'_>,
    key: &str,
    pages: &mut steps::Pages,
) -> Result<Page> {
    select(req, edition, key, Some(pages))
}

fn select(
    req: &Request,
    edition: Edition<'_>,
    key: &str,
    mut pages: Option<&mut steps::Pages>,
) -> Result<Page> {
    if req.extraction()?.1.is_some() {
        return Err(Failure::Permission);
    }
    let choice = Selected::from_key(key, edition.work_kind)?;
    let path = web::path::<Registration>(&choice.url).ok_or(Failure::Permission)?;
    if wrapper(path) {
        return Err(Failure::Permission);
    }
    let root = match pages.as_mut() {
        Some(reader) => reader.get(path)?,
        None => web::fetch::<Registration>(&choice.url)?,
    };
    let mut files = vec![];
    let links = collect(&choice, &root, &mut files)?;
    let mut failure = Failure::Unavailable;
    let mut queue = VecDeque::from(links);
    let mut visited = BTreeSet::from([path.to_owned()]);
    // Old handles only had room for one unambiguous wrapper. New handles
    // traverse at most three distinct named wrappers in document order.
    let mut remaining = pages
        .as_ref()
        .map_or(usize::from(queue.len() == 1), |reader| reader.remaining());
    while remaining > 0
        && let Some(link) = queue.pop_front()
    {
        if !visited.insert(link.clone()) {
            continue;
        }
        remaining -= 1;
        let reply = match pages.as_mut() {
            Some(reader) => reader.get(&link),
            None => web::fetch::<Registration>(&format!("{}/{link}", Registration::BASE)),
        };
        match reply.and_then(|html| collect(&choice, &html, &mut files)) {
            Ok(next) => queue.extend(next),
            Err(err) if steps::missing(&err) || err == Failure::Stale => failure = err,
            Err(err) => {
                failure = err;
                break;
            }
        }
    }
    // The upstream delegates general public embeds. Each installed service
    // receives only its own typed reference; there is no guest frame fetch.
    match sites::registered(req, edition, &choice.url, files) {
        Err(Failure::Unavailable) => Err(failure),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrapper_scope() {
        for p in ["trid/x", "trembed/one/"] {
            assert!(wrapper(p));
        }
        for p in [
            "trid/",
            "profile/trid/x",
            "trid/../x",
            "trembed/login",
            "trid/x?user=1",
            "trembed/admin/edit",
        ] {
            assert!(!wrapper(p));
        }
        assert!(landing("e2-1/ep/_27/").is_none());
    }
}
