// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1 invokeTopMovies / invokeModflix, with the public button
//! forms from MoviesmodProvider.load + loadLinks and TopmoviesProvider.
//! No wrapper unpacking, challenge client, domain bootstrap or redirect.
use super::{
    Episode, Failure, MOD, Row, Scope, Site, TOP, direct, preview,
    steps::{self, CLEAR, links_from, quality},
};

fn public(text: &str) -> bool {
    text.len() <= 512
        && !direct::excluded(text)
        && !preview(text)
        && !text.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
            matches!(
                w.to_ascii_lowercase().as_str(),
                "unblocked"
                    | "hrefli"
                    | "redirect"
                    | "shortlink"
                    | "premium"
                    | "private"
                    | "batch"
                    | "pack"
                    | "zip"
                    | "info"
                    | "locked"
                    | "login"
                    | "token"
                    | "drm"
                    | "promo"
                    | "sample"
                    | "special"
                    | "ova"
                    | "clip"
            )
        })
}

fn group(site: Site, value: &str, episode: Episode) -> Option<String> {
    if !public(value) || site == MOD && value.to_ascii_lowercase().contains("moviesmod") {
        return None;
    }
    let matched = match episode {
        Some((season, _)) => steps::matches_season(value, season),
        None => Scope::Film.permits(value, ""),
    };
    let resolution = quality(value)?;
    if !matched
        || site == MOD && resolution.eq_ignore_ascii_case("4k")
        || value
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter_map(quality)
            .any(|q| !q.eq_ignore_ascii_case(resolution))
    {
        return None;
    }
    Some(steps::delivery(value, resolution))
}

fn pages(site: Site, episode: Episode, rows: &[Row]) -> Result<Vec<(String, String)>, Failure> {
    let mut active = None;
    let mut pages: Vec<(String, String)> = Vec::new();
    let mut denied = false;
    let mut ambiguous = std::collections::BTreeSet::new();
    for row in rows {
        let [href, label, ..] = row.as_slice() else {
            continue;
        };
        let text = label.as_deref().unwrap_or_default();
        let Some(href) = href else {
            active = group(site, text, episode);
            continue;
        };
        let Some(hint) = &active else { continue };
        let button = text.to_ascii_lowercase();
        let required = match episode {
            None => "download",
            Some(_) if site == TOP => "g-drive",
            Some(_) => "episode",
        };
        if !button.contains(required)
            || !public(text)
            || !public(href)
            || quality(text)
                .is_some_and(|q| quality(hint).is_none_or(|v| !v.eq_ignore_ascii_case(q)))
            || episode.is_none() && !Scope::Film.permits(text, href)
            || episode.is_some_and(|(s, e)| {
                let plain = button.replace("episode links", "").replace("episodes", "");
                let scope = Scope::Episode(s, e);
                !scope.permits(plain.trim_end_matches("episode"), "")
                    || !scope.permits("", &href.replace("/episodes/", "/"))
            })
            || href.contains(['?', '=', '%', '#'])
        {
            continue;
        }
        let Ok(url) = steps::landing(site, href) else {
            denied = true;
            continue;
        };
        if let Some((_, previous)) = pages.iter().find(|(page, _)| page == &url) {
            if previous != hint {
                ambiguous.insert(url);
            }
        } else {
            pages.push((url, hint.clone()));
        }
    }
    pages.retain(|(url, _)| !ambiguous.contains(url));
    if pages.is_empty() && denied {
        return Err(Failure::Permission);
    }
    if site == TOP && episode.is_none() {
        pages.reverse();
    }
    Ok(pages)
}

pub(super) fn index(
    site: Site,
    body: &str,
    episode: Episode,
) -> Result<Vec<(String, String)>, Failure> {
    let (heading, button) = match (site, episode) {
        (TOP, None) => ("h3", "a.maxbutton"),
        (TOP, Some(_)) => ("div.single_post h3", "a.maxbutton"),
        (MOD, None) => ("div.thecontent h4", "a"),
        (MOD, Some(_)) => ("div.thecontent h3", "a"),
        _ => return Err(Failure::Unsupported),
    };
    let selector = format!("{heading}:not([href]), {heading} + * {button}{CLEAR}");
    pages(site, episode, &links_from(body, &selector)?)
}

fn selected(site: Site, episode: Episode, rows: Vec<Row>, hint: &str) -> Vec<Row> {
    let mut result = Vec::new();
    let mut selected = episode.is_none();
    for mut row in rows {
        let [href, label, _, _] = row.as_mut_slice() else {
            continue;
        };
        let text = label.as_deref().unwrap_or_default();
        let Some(href) = href else {
            selected =
                episode.is_some_and(|(s, e)| public(text) && Scope::Season(s, e).permits(text, ""));
            continue;
        };
        if !public(text) || !public(href) || href.contains(['?', '=', '%', '#']) {
            continue;
        }
        // A registered player's /embed/ route is not a second article
        // heading. The shared collector still checks the full player key,
        // edition and file identifier before accepting a proposal.
        let path = if super::super::film::player_origin(href) {
            ""
        } else {
            href.as_str()
        };
        if let Some((s, e)) = episode {
            if !selected || !Scope::Episode(s, e).permits(text, path) {
                continue;
            }
        } else if !Scope::Film.permits(text, path)
            || site == TOP && !text.to_ascii_lowercase().contains("server")
        {
            continue;
        }
        if quality(text).is_some_and(|local| {
            quality(hint).is_some_and(|group| !group.eq_ignore_ascii_case(local))
        }) {
            continue;
        }
        if !href.ends_with(".vtt") && !href.ends_with(".srt") {
            let group = direct::audio(hint);
            let local = direct::audio(text);
            if group != (None, None) && local != (None, None) && group != local {
                continue;
            }
            *label = Some(format!("{text} {hint}"));
        }
        result.push(row);
    }
    result
}

fn file_selector(site: Site, episode: Episode) -> Result<String, Failure> {
    // Project a single ordered list with the public-control guard applied
    // once, including when one anchor matches more than one button class.
    match (site, episode) {
        (TOP, None) => Ok(format!("a.maxbutton-5{CLEAR}")),
        (MOD, None) => Ok(format!(
            ":is(p a.maxbutton,a.maxbutton-1,a.maxbutton-5){CLEAR}"
        )),
        (TOP | MOD, Some(_)) => Ok(format!(":is(h3,h4):not([href]), :is(h3,h4) a{CLEAR}")),
        _ => Err(Failure::Unsupported),
    }
}

pub(super) fn files(
    site: Site,
    body: &str,
    episode: Episode,
    hint: &str,
) -> Result<Vec<Row>, Failure> {
    let selector = file_selector(site, episode)?;
    Ok(selected(site, episode, links_from(body, &selector)?, hint))
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::{media::Edition, playback::Links};

    fn row(href: Option<&str>, title: &str) -> Row {
        vec![href.map(str::to_owned), Some(title.into()), None, None]
    }

    #[test]
    fn button_selectors_fit_one_host_projection() {
        for site in [TOP, MOD] {
            for episode in [None, Some((2, 3))] {
                let selector = file_selector(site, episode).unwrap();
                assert!(selector.len() <= 512);
                assert_eq!(selector.matches(CLEAR).count(), 1);
            }
        }
    }

    #[test]
    fn registry_country_and_native_coordinates_do_not_cross_branches() {
        assert!(TOP.eligible("movie", Some(true)));
        assert!(!TOP.eligible("anime", Some(true)));
        assert!(!TOP.eligible("series", Some(false)));
        assert!(MOD.eligible("series", Some(false)));
        assert!(MOD.eligible("anime", None));
        assert!(!MOD.eligible("movie", Some(true)));
        assert!(!MOD.eligible("series", None));
        assert!(TOP.stepped("movie") && MOD.stepped("anime"));
    }

    #[test]
    fn topmovies_reverses_public_film_groups_without_following_wrappers() {
        let rows = [
            row(None, "Film 720p"),
            row(Some("/first/"), "Download"),
            row(None, "Film 1080p"),
            row(Some("/last/"), "Download"),
            row(Some("/redirect/?url=opaque"), "Download"),
            row(Some("https://other.example/download/"), "Download"),
            row(Some("/unblocked/file/"), "Download"),
            row(None, "Batch/Zip 480p"),
            row(Some("/batch/"), "Download"),
            row(None, "Season 3 720p"),
            row(Some("/wrong/"), "Download"),
        ];
        assert_eq!(
            pages(TOP, None, &rows).unwrap(),
            [
                (format!("{}/last/", TOP.origin), "1080p".to_owned()),
                (format!("{}/first/", TOP.origin), "720p".to_owned()),
            ]
        );
        let only_wrappers = [
            row(None, "Film 1080p"),
            row(Some("/download/?url=opaque"), "Download"),
        ];
        assert!(pages(MOD, None, &only_wrappers).unwrap().is_empty());
    }

    #[test]
    fn season_gate_and_publisher_rows_keep_exact_files_and_registered_players() {
        let episode = Some((2, 3));
        let groups = [
            row(None, "S02 720p"),
            row(Some("/season-2/"), "Episode Links"),
            row(None, "Season 20 1080p"),
            row(Some("/season-20/"), "Episode Links"),
            row(None, "S02 1080p 720p"),
            row(Some("/mixed/"), "Episode Links"),
        ];
        let pages = pages(MOD, episode, &groups).unwrap();
        assert_eq!(
            pages,
            [(format!("{}/season-2/", MOD.origin), "720p".to_owned())]
        );
        let anchors = vec![
            row(None, "Episode 03"),
            row(Some("/media/S02E03.mp4"), "Episode 03"),
            row(Some("/media/S02E03.vtt"), "English subtitles"),
            row(Some("https://driveleech.net/file/Unit03"), "Episode 03"),
            row(Some("https://driveleech.pro/file/Unit04"), "Episode 03"),
            row(
                Some("https://driveleech.net.invalid/file/Unit05"),
                "Episode 03",
            ),
            row(Some("https://foreign.example/other.mp4"), "Episode 03"),
            row(Some("/media/S02E03-04.mp4"), "Episode 03"),
            row(Some("/media/file.mp4"), "1x03"),
            row(Some("/media/clip.mp4"), "Episode 03"),
            row(None, "Episode 30"),
            row(Some("https://driveleech.net/file/Unit30"), "Episode 30"),
        ];
        let candidates = selected(MOD, episode, anchors, &pages[0].1);
        let mut links = Links::default();
        let picks =
            direct::routed(MOD, "series", Scope::Episode(2, 3), &candidates, &mut links).unwrap();
        assert!(picks.direct);
        assert_eq!(picks.tracks.len(), 2);
        assert!(
            picks
                .tracks
                .iter()
                .any(|track| track.deferred_key.as_deref()
                    == Some("extract/host/driveleech.net/csx1.file.Unit03"))
        );
        assert!(
            picks
                .tracks
                .iter()
                .all(|track| track.url.is_none() && !track.download && !track.cast)
        );
        let media = links.segment(Edition::series(), "selection").unwrap();
        assert_eq!(media.tracks.len(), 2);
        assert!(media.tracks.iter().any(|track| track.kind == "subtitle"));
    }

    #[test]
    fn same_landing_with_conflicting_cuts_is_ambiguous() {
        let groups = [
            row(None, "Season 2 720p Hindi Dubbed"),
            row(Some("/one/"), "G-Drive"),
            row(None, "Season 2 720p Dual Audio"),
            row(Some("/one/"), "G-Drive"),
        ];
        assert!(pages(TOP, Some((2, 3)), &groups).unwrap().is_empty());
    }
}
