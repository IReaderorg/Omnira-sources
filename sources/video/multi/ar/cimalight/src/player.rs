// SPDX-License-Identifier: Apache-2.0
use crate::{Registration as Site, arabic, coordinates::Selected, grid::Layout, sites, tabs};
use omnira_regional_video::web::{self, Result, Row, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};

fn add(files: &mut Vec<Row>, html: &str, selector: &str, field: &'static str) -> Result<()> {
    let selector = format!(
        "{selector}:not([data-premium]):not([data-protected]):not(.paid){}",
        arabic::PUBLIC
    );
    for row in web::rows(html, &selector, &[("", field), ("", "title"), ("", "")], 64)? {
        let Some(url) = web::field(&row, 0) else {
            continue;
        };
        let link = if url.starts_with("//") {
            format!("https:{url}")
        } else {
            url.to_owned()
        };
        if !link.starts_with("https://") || link.contains(['?', '#', '%', '@', '\\']) {
            continue;
        }
        // A player alias or masked host must never be substituted for a
        // registered server, even when the link resembles a direct file.
        let special = (0..3).filter_map(|i| web::field(&row, i)).any(|s| {
            let value = s.to_ascii_lowercase();
            value.contains("streamwish") || value.contains("hgcloud") || value.contains("premium")
        });
        if special {
            continue;
        }
        files.push(vec![
            Some(link),
            web::field(&row, 1).map(str::to_owned),
            web::field(&row, 2).map(str::to_owned),
        ]);
    }
    Ok(())
}

pub(super) fn open(layout: Layout, req: &Request, edition: Edition<'_>, key: &str) -> Result<Page> {
    if req.extraction()?.1.is_some() {
        return Err(Failure::Permission);
    }
    let choice = Selected::from_key(key, edition.work_kind)?;
    let html = web::fetch::<Site>(&choice.url)?;
    let path = web::path::<Site>(&choice.url).ok_or(Failure::Permission)?;
    let info = Site::details(path, &html)?;
    choice.confirm(&info.title)?;
    if choice.episode.is_none()
        && (tabs::groups(layout, &html)? || arabic::episode(&info.title).is_some())
    {
        return Err(Failure::Stale);
    }
    let mut files = Vec::new();
    let selector = match layout {
        Layout::Elif => {
            add(&mut files, &html, "link[itemprop=embedUrl]", "href")?;
            "#BiBplayer a.xtgo[href]"
        }
        Layout::CimaLight => "a.xtgo[href]",
    };
    let wrappers = arabic::files(&html, selector, "href")?;
    let mut pages = std::collections::BTreeSet::new();
    for row in wrappers {
        let Some(url) = web::field(&row, 0).and_then(arabic::url) else {
            continue;
        };
        if url != choice.url
            && web::path::<Site>(&url).is_some_and(|p| {
                !p.split('/')
                    .any(|v| matches!(v, "proxy" | "go" | "goto" | "redirect" | "out" | "ads"))
            })
        {
            pages.insert(url);
        }
    }
    // No cookie manager, domain substitution, custom headers or protected
    // server retries. Submit the exact active control for separate review.
    if pages.len() == 1
        && let Some(url) = pages.first()
    {
        let body = web::fetch::<Site>(url)?;
        for row in web::rows(
            &body,
            "h1[itemprop=name],.serie_eps a.active",
            &[("", "")],
            16,
        )? {
            if let Some(title) = web::field(&row, 0) {
                choice.confirm(title)?;
            }
        }
        add(
            &mut files,
            &body,
            ".embeding ul li[data-embed]",
            "data-embed",
        )?;
    }
    sites::registered(req, edition, &choice.url, files)
}
