// SPDX-License-Identifier: Apache-2.0
use super::{
    Registration, Shape, arabic, shape,
    sites::{self, routes::Service},
};
use omnira_regional_video::web::{self, Result, Row, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};

fn controls(html: &str) -> Result<Vec<Row>> {
    // Public literal values only. Reject interactive, header-dependent and
    // protected players before parsing nested source or subtitle elements.
    if !web::rows(html,
        "[data-drm],[data-license],[data-headers],[data-encrypted],[data-cookie],[data-key],[data-referer],[data-premium],video[hidden],video.trailer,video.ad,video.preview",
        &[("","id")], 16)?.is_empty()
    {
        return Err(Failure::Permission);
    }
    let players = web::rows(html, "video", &[("", "id")], 8)?;
    if players.len() > 1 {
        return Err(Failure::Unavailable);
    }
    let selector = concat!(
        "[data-link],[data-embed],[data-server-url],[data-iframe],iframe,video,video source,",
        "video track[kind='subtitles'],video track[kind='captions'],",
        ".serversList a[href],.servers-list a[href],.server-list a[href],.serverList a[href],",
        ".watch-servers a[href],.watch_servers a[href],.watchServers a[href],.watch-servers-list a[href],",
        ".player-servers a[href],.playerServers a[href],#servers a[href],#serversList a[href],",
        ".download-servers a[href],.download-servers-list a[href],.downloads-list a[href],",
        ".donwload-servers-list a[href],.downloadsList a[href],#watch-servers a[href]"
    );
    // All branches must pass the same clear-player predicate.
    let selector = selector
        .split(',')
        .map(|item| {
            format!("{item}:not([hidden]):not(.ad):not(.preview):not(.trailer):not([data-preview])")
        })
        .collect::<Vec<_>>()
        .join(",");
    let mut files = vec![];
    for row in web::rows(
        html,
        &selector,
        &[
            ("", "data-server-url"),
            ("", "data-link"),
            ("", "data-embed"),
            ("", "data-iframe"),
            ("", "src"),
            ("", "data-src"),
            ("", "data-lazy-src"),
            ("", "data-url"),
            ("", "href"),
            ("", "label"),
            ("", "data-quality"),
            ("", ""),
            ("", "type"),
            ("", "hreflang"),
            ("", "srclang"),
            ("", "onclick"),
        ],
        128,
    )? {
        if row[15].is_some() {
            continue;
        }
        let label = web::field(&row, 9).or_else(|| web::field(&row, 10));
        for raw in (0..9).filter_map(|i| web::field(&row, i)) {
            if raw.len() > 4096
                || !(raw.starts_with("https://") || raw.starts_with('/'))
                || raw.contains(['<', '>', '"', '\''])
            {
                continue;
            }
            if files.len() == 128 {
                return Err(Failure::InvalidResponse);
            }
            files.push(vec![
                Some(raw.into()),
                label.map(str::to_owned),
                row[11].clone(),
                row[12].clone(),
                row[13].clone(),
                row[14].clone(),
            ]);
        }
    }
    Ok(files)
}

fn selected(target: &str, kind: &str) -> Result<String> {
    let collection = target.strip_prefix("franchise/");
    let path = arabic::expand(collection.unwrap_or(target))?;
    match (shape(&path), collection, kind) {
        (Some(Shape::Film), None, "movie")
        | (Some(Shape::Episode), None, "series")
        | (Some(Shape::Film), Some(_), "series") => Ok(path),
        _ => Err(Failure::Permission),
    }
}

pub(super) fn open(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
    let path = selected(target, edition.work_kind)?;
    let detail = format!("{}/{}/", Registration::BASE, path.trim_end_matches('/'));
    let watch = format!("{detail}watch/");
    let page = web::fetch::<Registration>(&watch)?;
    let files = controls(&page)?;
    // Only an empty, successfully served watch page can fall back to the
    // corresponding public article. Never retry or change an origin on denial.
    let (url, files) = if files.is_empty() {
        let page = web::fetch::<Registration>(&detail)?;
        (detail, controls(&page)?)
    } else {
        (watch, files)
    };
    sites::choose(
        req,
        edition,
        &url,
        files,
        &[Service::Vidoza, Service::Videzz, Service::KoramaUp],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_kind_is_bound_to_the_selected_variant() {
        assert!(selected("movies/river/", "series").is_err());
        assert!(selected("franchise/movies/river/", "series").is_ok());
        assert!(selected("franchise/episode/river/", "series").is_err());
        assert!(selected("episode/river/", "movie").is_err());
    }
}
