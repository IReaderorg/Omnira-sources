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
    let protected = concat!(
        "[data-drm],[data-license],[data-headers],[data-encrypted],[data-cookie],[data-key],",
        "[data-referer],[data-premium],[data-locked],[data-protected],[data-auth],[data-token],",
        "[data-signed],[srcdoc],video[hidden],video.trailer,video.ad,video.preview,",
        "video[data-preview],video[onclick]"
    );
    if !web::rows(html, protected, &[("", "id")], 16)?.is_empty() {
        return Err(Failure::Permission);
    }
    let players = web::rows(html, "video", &[("", "id")], 8)?;
    if players.len() > 1 {
        return Err(Failure::Unavailable);
    }
    let selector = concat!(
        "[data-link],[data-embed],[data-server-url],[data-iframe],iframe,video,video source,",
        "video track[kind='subtitles'],video track[kind='captions'],",
        ".serversList a,.servers-list a,.server-list a,.serverList a,",
        ".watch-servers a,.watch_servers a,.watchServers a,.watch-servers-list a,",
        ".player-servers a,.playerServers a,#servers a,#serversList a,",
        ".download-servers a,.download-servers-list a,.downloads-list a,",
        ".donwload-servers-list a,.downloadsList a,#watch-servers a"
    );
    // Apply visibility to each row once. Repeating the predicate on every
    // branch exceeds the host's 512-byte selector budget.
    let mut files = vec![];
    let mut rejected = false;
    for row in sites::player_rows(
        html,
        selector,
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
            ("", "hidden"),
            ("", "data-preview"),
            ("", "class"),
            ("", "title"),
            ("", "data-expiry"),
            ("", "data-expires"),
            ("", "data-expires-at"),
            ("", "expires"),
        ],
        128,
    )? {
        if row[15..18].iter().any(Option::is_some)
            || web::field(&row, 18).is_some_and(|classes| {
                classes
                    .split_ascii_whitespace()
                    .any(|name| matches!(name, "ad" | "preview" | "trailer"))
            })
        {
            continue;
        }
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
            let mut control = vec![
                Some(raw.into()),
                row[9].clone(),
                row[11].clone(),
                row[12].clone(),
                row[13].clone(),
                row[14].clone(),
                row[10].clone(),
                row[19].clone(),
                None,
            ];
            control.extend_from_slice(&row[20..]);
            if let Some(file) = sites::control(control) {
                files.push(file);
            } else {
                rejected = true;
            }
        }
    }
    if rejected && files.is_empty() {
        return Err(Failure::Unavailable);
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
