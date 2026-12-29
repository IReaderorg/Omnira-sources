// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic, coordinates::Selected, episodes, sites};
use omnira_regional_video::web::{self, Result, Row};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};

fn controls(html: &str, files: &mut Vec<Row>) -> Result<()> {
    let selectors = [
        (
            ".WatchList li[data-embed-url]",
            "data-embed-url",
            "data-embed-url",
        ),
        ("iframe:not([srcdoc])", "data-src", "src"),
    ];
    for (selector, primary, secondary) in selectors {
        let scoped = format!(
            "{selector}:not([data-premium]):not(.promotion){}",
            arabic::PUBLIC
        );
        for row in web::rows(
            html,
            &scoped,
            &[
                ("", primary),
                ("", secondary),
                ("strong, a, span", ""),
                ("", "title"),
            ],
            64,
        )? {
            let Some(value) = web::field(&row, 0).or_else(|| web::field(&row, 1)) else {
                continue;
            };
            let link = if value.starts_with("//") {
                format!("https:{value}")
            } else {
                value.to_owned()
            };
            if !link.starts_with("https://") {
                continue;
            }
            let label = web::field(&row, 2).or_else(|| web::field(&row, 3));
            files.push(vec![Some(link), label.map(str::to_owned)]);
            if files.len() > 128 {
                return Err(Failure::InvalidResponse);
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
    let html = web::fetch::<Registration>(&choice.url)?;
    if choice.episode.is_none() && episodes::has_groups(&html)? {
        return Err(Failure::Stale);
    }
    for row in web::rows(
        &html,
        "h1, meta[property='og:title'], .video-tags-wrap a, .SeasonsEpisodes a.active, select.episodeoption option[selected]",
        &[("", "content"), ("", "title"), ("", "")],
        64,
    )? {
        let Some(label) = (0..3).find_map(|i| web::field(&row, i)) else {
            continue;
        };
        if label == "select-ep" {
            continue;
        }
        choice.confirm(label)?;
    }
    let mut files = vec![];
    controls(&html, &mut files)?;
    // Only explicit, public on-site player pages exposed by the selected
    // item. Query-based PHP handoffs and redirects stay unavailable.
    let links = arabic::files(&html, "a.xtgo[href]", "href")?;
    let mut pages = std::collections::BTreeSet::new();
    for item in links {
        if let Some(page) = web::field(&item, 0).and_then(arabic::url)
            && page != choice.url
        {
            pages.insert(page);
        }
    }
    if pages.len() == 1
        && let Some(page) = pages.first()
    {
        let more = web::fetch::<Registration>(page)?;
        controls(&more, &mut files)?;
    }
    sites::registered(req, edition, &choice.url, files)
}
