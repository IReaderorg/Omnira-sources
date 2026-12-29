// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic, coordinates::Selected, episodes, sites};
use omnira_regional_video::web::{self, Result, Row};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};

fn choices(body: &str) -> Result<Vec<Row>> {
    let mut files = vec![];
    for (pattern, first, second) in [
        (
            "div#WatchServers button.watchButton",
            "data-embed-url",
            "data-embed",
        ),
        (
            "div#WatchServers button.watchbutton",
            "data-embed-url",
            "data-embed",
        ),
        ("div#Playerholder iframe:not([srcdoc])", "src", "src"),
    ] {
        let selector = format!(
            "{pattern}:not([data-premium]):not(.promotion){}",
            arabic::PUBLIC
        );
        for row in web::rows(
            body,
            &selector,
            &[("", first), ("", second), ("", "title"), ("", "")],
            64,
        )? {
            let Some(href) = web::field(&row, 0).or_else(|| web::field(&row, 1)) else {
                continue;
            };
            let link = if href.starts_with("//") {
                format!("https:{href}")
            } else {
                href.to_owned()
            };
            if link.starts_with("https://") {
                files.push(vec![
                    Some(link),
                    web::field(&row, 2).map(str::to_owned),
                    web::field(&row, 3).map(str::to_owned),
                ]);
            }
        }
    }
    for row in arabic::files(body, "#Playerholder video track", "src")? {
        files.push(row);
    }
    Ok(files)
}

fn confirm(choice: &Selected, html: &str) -> Result<()> {
    for row in web::rows(
        html,
        "#pds-title,h1,.pwr-episode-grid a.active,.pwr-breadcrumb a",
        &[("", "title"), ("", "")],
        64,
    )? {
        for text in [0, 1].into_iter().filter_map(|i| web::field(&row, i)) {
            choice.confirm(text)?;
            if choice.episode.is_none() && arabic::episode(text).is_some() {
                return Err(Failure::Stale);
            }
        }
    }
    Ok(())
}

pub(super) fn open(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
    if req.extraction()?.1.is_some() {
        return Err(Failure::Permission);
    }
    let choice = Selected::from_key(target, edition.work_kind)?;
    let page = web::fetch::<Registration>(&choice.url)?;
    confirm(&choice, &page)?;
    if choice.episode.is_none() && episodes::groups(&page)? {
        return Err(Failure::Stale);
    }
    // A listed watch action is authoritative. Never pick an unrelated
    // frame from the detail page when that action is restricted.
    let actions = web::rows(&page, "a.xtgo", &[("", "href")], 4)?;
    if actions.is_empty() {
        return sites::registered(req, edition, &choice.url, choices(&page)?);
    }
    let public = arabic::files(&page, "a.xtgo[href]", "href")?;
    if public.len() != actions.len() {
        return Err(Failure::Permission);
    }
    let mut next = None;
    for row in public {
        let url = web::field(&row, 0)
            .and_then(arabic::url)
            .ok_or(Failure::Permission)?;
        if url == choice.url || next.as_ref().is_some_and(|v| v != &url) {
            return Err(Failure::Stale);
        }
        next = Some(url);
    }
    let next = next.ok_or(Failure::Unavailable)?;
    let play = web::fetch::<Registration>(&next)?;
    confirm(&choice, &play)?;
    sites::registered(req, edition, &next, choices(&play)?)
}
