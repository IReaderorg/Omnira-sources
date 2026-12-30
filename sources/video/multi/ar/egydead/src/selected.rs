// SPDX-License-Identifier: Apache-2.0
use super::{
    Registration, Shape, arabic, shape,
    sites::{self, routes::Service},
};
use omnira_regional_video::{
    episode,
    web::{self, Result, Row, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};

fn agrees<'a>(
    selected: Option<episode::Coordinates>,
    labels: impl Iterator<Item = &'a str>,
) -> bool {
    let mut found = selected.unwrap_or_default();
    for label in labels {
        if arabic::blocked(label) {
            return false;
        }
        let Some(combined) = episode::include(found, label) else {
            return false;
        };
        found = combined;
    }
    selected.is_some() || found == (None, None)
}

fn conflicting_sources(row: &Row) -> bool {
    let mut sources = (4..=6)
        .filter_map(|i| web::field(row, i))
        .filter(|src| *src != "about:blank");
    sources
        .next()
        .is_some_and(|first| sources.any(|next| next != first))
}

fn controls(html: &str, selected: Option<episode::Coordinates>) -> Result<Vec<Row>> {
    // Public literal values only. Reject interactive, header-dependent and
    // protected players before parsing nested source or subtitle elements.
    let protected = concat!(
        "[data-drm],[data-license],[data-headers],[data-encrypted],[data-cookie],[data-key],",
        "[data-referer],[data-premium],[data-locked],[data-protected],[data-auth],[data-token],",
        "[data-signed],[srcdoc],video[hidden],video.trailer,video.ad,video.preview,",
        "video[data-preview],video[onclick],[data-crypt],[data-password]"
    );
    if !web::rows(html, protected, &[("", "id")], 16)?.is_empty() {
        return Err(Failure::Permission);
    }
    let players = sites::player_rows(
        html,
        "video",
        &[
            ("", "label"),
            ("", "data-quality"),
            ("", "title"),
            ("", "data-expiry"),
            ("", "data-expires"),
            ("", "data-expires-at"),
            ("", "expires"),
            ("", "aria-disabled"),
            ("", "aria-hidden"),
            ("", "disabled"),
        ],
        8,
    )?;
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
    let fields = [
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
    ];
    let rows = sites::player_rows(html, selector, &fields, 128)?;
    if rows.is_empty() {
        return Ok(files);
    }
    // Keep the ABI 1 field limit. Project flags on the identical selector,
    // and only inherit the sole video parent's constraints on its own URLs.
    let flags = sites::player_rows(
        html,
        selector,
        &[
            ("", "aria-disabled"),
            ("", "aria-hidden"),
            ("", "disabled"),
            ("strong", ""),
        ],
        128,
    )?;
    if flags.len() != rows.len() {
        return Err(Failure::InvalidResponse);
    }
    let parent = players
        .first()
        .filter(|fields| fields.iter().any(Option::is_some));
    let mut nested = std::collections::BTreeSet::new();
    if parent.is_some() {
        for child in web::rows(html, "video source,video track", &fields[..9], 128)? {
            nested.extend(child.into_iter().flatten());
        }
    }
    for (row, flags) in rows.into_iter().zip(flags) {
        if conflicting_sources(&row) || disabled(&flags) {
            rejected = true;
            continue;
        }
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
            let owner = parent.filter(|_| nested.contains(raw));
            let labels = [9, 10, 11, 19]
                .into_iter()
                .filter_map(|i| web::field(&row, i))
                .chain(web::field(&flags, 3))
                .chain(
                    owner
                        .into_iter()
                        .flat_map(|v| v.iter().take(3).filter_map(Option::as_deref)),
                )
                .chain(std::iter::once(episode::filename(raw)));
            if owner.is_some_and(|p| disabled(&p[7..])) || !agrees(selected, labels) {
                rejected = true;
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
                flags[3].clone(),
            ];
            control.extend_from_slice(&row[20..]);
            if let Some(player) = owner {
                control.extend_from_slice(&player[3..7]);
            }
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

fn disabled(flags: &[Option<String>]) -> bool {
    flags[2].is_some()
        || flags[..2]
            .iter()
            .flatten()
            .any(|v| v.trim().eq_ignore_ascii_case("true"))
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
    let scope = if shape(&path) == Some(Shape::Episode) {
        let raw = web::form_value(&path).ok_or(Failure::InvalidResponse)?;
        let slug = raw
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .ok_or(Failure::InvalidResponse)?;
        Some(episode::explicit(slug).ok_or(Failure::Stale)?)
    } else {
        None
    };
    let detail = format!("{}/{}/", Registration::BASE, path.trim_end_matches('/'));
    let watch = format!("{detail}watch/");
    let page = web::fetch::<Registration>(&watch)?;
    let files = controls(&page, scope)?;
    // Only an empty, successfully served watch page can fall back to the
    // corresponding public article. Never retry or change an origin on denial.
    let (url, files) = if files.is_empty() {
        let page = web::fetch::<Registration>(&detail)?;
        (detail, controls(&page, scope)?)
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
    fn a_quality_label_cannot_hide_a_different_episode_or_film() {
        let first = Some((Some(1), Some(1)));
        assert!(agrees(
            first,
            ["720p", "الحلقة ١", "S01E01.mp4"].into_iter()
        ));
        assert!(!agrees(first, ["720p", "الحلقة ٢"].into_iter()));
        assert!(!agrees(None, ["S01E01"].into_iter()));
        assert!(!agrees(first, ["720p", "trailer"].into_iter()));
    }

    #[test]
    fn blank_or_matching_lazy_sources_are_not_conflicts() {
        let mut row = vec![None; 7];
        row[4] = Some("about:blank".into());
        row[5] = Some("/river.mp4".into());
        row[6] = row[5].clone();
        assert!(!conflicting_sources(&row));
        row[4] = Some("/other.mp4".into());
        assert!(conflicting_sources(&row));
    }

    #[test]
    fn request_kind_is_bound_to_the_selected_variant() {
        assert!(selected("movies/river/", "series").is_err());
        assert!(selected("franchise/movies/river/", "series").is_ok());
        assert!(selected("franchise/episode/river/", "series").is_err());
        assert!(selected("episode/river/", "movie").is_err());
    }
}
