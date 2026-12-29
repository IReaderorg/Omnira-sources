// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1, CineStreamExtractors.invokeTokyoInsider (1375–1403).
//! Both responses are HTML. File links are only proposed for player review.
use super::{anime_direct, anizone};
use omnira_source_sdk::{
    capabilities::Failure, host::utilities, simple::encode_query_component,
    templates::playback::Links,
};
use serde_json::json;

pub(super) const ORIGIN: &str = "https://www.tokyoinsider.com";
pub(super) const NAME: &str = "TokyoInsider";
type Row = Vec<Option<String>>;

fn work_path(title: &str, episode: Option<u32>) -> Result<String, Failure> {
    if title.len() > 256
        || title.trim() != title
        || title.contains(['/', '\\', '#', '?', '%', '_'])
        || title.chars().any(char::is_control)
        || !title.chars().any(char::is_alphanumeric)
        || anizone::preview(title)
    {
        return Err(Failure::Unavailable);
    }
    let initial = title
        .chars()
        .next()
        .filter(|c| c.is_alphabetic())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "0".into());
    let name = encode_query_component(&title.replace(' ', "_"));
    let kind = if episode.is_some() { "TV" } else { "Movie" };
    Ok(format!(
        "/anime/{}/{name}_({kind})",
        encode_query_component(&initial)
    ))
}

pub(super) fn supports(title: &str, id: &str) -> bool {
    anime_direct::episode(id).is_ok_and(|episode| work_path(title, episode).is_ok())
}

// A decimal special, range, different season or trailer cannot stand in for
// the requested broadcast. Only the site can provide its second page path.
fn selected(label: &str, episode: Option<u32>) -> bool {
    let mut words = label.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    match episode {
        Some(n) => {
            first.eq_ignore_ascii_case("episode")
                && words.next().and_then(super::coordinate) == Some(n)
                && words.next().is_none()
        }
        None => {
            label.trim().eq_ignore_ascii_case("movie")
                || label.trim().eq_ignore_ascii_case("full movie")
        }
    }
}

fn clear(row: &Row, episode: Option<u32>) -> bool {
    let [
        Some(label),
        Some(href),
        coordinate,
        drm,
        preview,
        headers,
        trailer,
        proxy,
    ] = row.as_slice()
    else {
        return false;
    };
    label.len() <= 512
        && href.len() <= 4096
        && !anizone::preview(label)
        && coordinate
            .as_deref()
            .is_none_or(|raw| episode.is_some() && super::coordinate(raw) == episode)
        && [drm, preview, trailer, proxy]
            .iter()
            .all(|v| v.as_deref().is_none_or(|s| matches!(s, "false" | "0")))
        && headers.is_none()
}

fn detail(work: &str, episode: Option<u32>, rows: &[Row]) -> Result<String, Failure> {
    let mut found: Option<&str> = None;
    for row in rows {
        let [Some(label), Some(href), ..] = row.as_slice() else {
            continue;
        };
        if label.len() > 512 || !selected(label, episode) {
            continue;
        }
        if !clear(row, episode) {
            return Err(Failure::Unavailable);
        }
        let path = href.strip_prefix(ORIGIN).unwrap_or(href);
        let child = path
            .strip_prefix(work)
            .and_then(|s| s.strip_prefix('/'))
            .map(|s| s.strip_suffix('/').unwrap_or(s))
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 128
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            })
            .ok_or(Failure::Permission)?;
        let clean = child.replace(['-', '_'], " ");
        if !selected(&clean, episode) || found.is_some_and(|prior| prior != path) {
            return Err(Failure::Unavailable);
        }
        found = Some(path);
    }
    found
        .map(|path| format!("{ORIGIN}{path}"))
        .ok_or(Failure::Unavailable)
}

// A release label describes the individual file. A subtitle tag alone
// cannot establish the spoken language or create a separate caption URL.
fn audio(label: &str) -> (Option<&'static str>, Option<&str>) {
    let mut edition = None;
    let mut spoken = None;
    for text in label
        .split('[')
        .skip(1)
        .filter_map(|s| s.split_once(']').map(|p| p.0.trim()))
    {
        let (variant, lang) = if let Some(value) = anime_direct::edition(text) {
            (value, None)
        } else if let Some((language, tag)) = text.rsplit_once(' ')
            && anime_direct::edition(tag) == Some("dub")
            && let Some(language) = anime_direct::language(language)
        {
            ("dub", Some(language))
        } else {
            continue;
        };
        if edition.is_some_and(|old| old != variant)
            || spoken.is_some() && lang.is_some() && spoken != lang
        {
            return (None, None);
        }
        edition = Some(variant);
        spoken = spoken.or(lang);
    }
    (edition, spoken)
}

fn files(episode: Option<u32>, rows: &[Row], links: &mut Links) -> Result<(), Failure> {
    let mut streams = Vec::new();
    for row in rows {
        let [Some(label), Some(url), ..] = row.as_slice() else {
            continue;
        };
        if !clear(row, episode) {
            continue;
        }
        let Some(id) = anime_direct::media_id(url) else {
            continue;
        };
        let file = url
            .split('?')
            .next()
            .unwrap_or_default()
            .rsplit('/')
            .next()
            .unwrap_or_default();
        if !anime_direct::same_episode(label, episode) || !anime_direct::same_episode(file, episode)
        {
            continue;
        }
        let (edition, lang) = audio(label);
        streams.push(
            json!({"url":url,"id":id,"server":NAME,"name":label,"title":file,
            "edition":edition,"lang":lang}),
        );
    }
    super::collect(&streams, &[], links)
}

fn anchors(html: &str, selector: &str, limit: u32) -> Result<Vec<Row>, Failure> {
    utilities::html_rows(
        html,
        selector,
        &[
            ("", ""),
            ("", "href"),
            ("", "data-episode"),
            ("", "data-drm"),
            ("", "data-preview"),
            ("", "data-headers"),
            ("", "data-trailer"),
            ("", "data-proxy"),
        ],
        limit,
    )
    .map_err(|_| Failure::InvalidResponse)
}

pub(super) fn resolve(title: &str, id: &str, links: &mut Links) -> Result<(), Failure> {
    let episode = anime_direct::episode(id)?;
    let work = work_path(title, episode)?;
    let index = anchors(
        &super::get(&format!("{ORIGIN}{work}"))?,
        "a.download-link[href]",
        1024,
    )?;
    let url = detail(&work, episode, &index)?;
    let rows = anchors(&super::get(&url)?, "div.c_h2 > div > a[href]", 128)?;
    files(episode, &rows, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    fn anchor(label: &str, path: &str) -> Row {
        vec![
            Some(label.into()),
            Some(path.into()),
            None,
            None,
            None,
            None,
            None,
            None,
        ]
    }

    #[test]
    fn title_and_episode_define_both_requests_without_guessing_a_link() {
        let show = work_path("River Light", Some(2)).unwrap();
        assert_eq!(show, "/anime/R/River_Light_(TV)");
        assert_eq!(
            work_path("3 Nights", None).unwrap(),
            "/anime/0/3_Nights_(Movie)"
        );
        let selected = format!("{show}/Episode_2");
        let links = [
            anchor("Episode 20", &format!("{show}/Episode_20")),
            anchor("Episode 2.5", &format!("{show}/Episode_2.5")),
            anchor("Episode 02", &selected),
        ];
        assert_eq!(
            detail(&show, Some(2), &links).unwrap(),
            format!("{ORIGIN}{selected}")
        );
        assert!(detail(&show, Some(2), &links[..2]).is_err());
        for bad in ["../River", "River/Sea", "Moon?alt", "Trailer", "Foo%2Fbar"] {
            assert!(work_path(bad, Some(1)).is_err());
        }
        let film = work_path("River Light", None).unwrap();
        let page = anchor("Movie", &format!("{film}/Movie"));
        assert!(detail(&film, None, &[page]).is_ok());
    }

    #[test]
    fn ambiguous_foreign_and_conflicting_choices_are_closed() {
        let show = work_path("River Light", Some(2)).unwrap();
        let path = format!("{show}/Episode_2");
        for bad in [
            "//other.example.org/item".to_string(),
            "https://www.tokyoinsider.com.evil.example.org/file".to_string(),
            format!("{show}/Episode_20"),
            format!("{show}/Episode_2?next=3"),
            format!("{show}/../Episode_2"),
            format!("{show}/%2e%2e"),
            "/anime/R/River_Light_2_(TV)/Episode_2".to_string(),
        ] {
            assert!(detail(&show, Some(2), &[anchor("Episode 2", &bad)]).is_err());
        }
        let mut a = anchor("Episode 2", &path);
        let b = anchor("Episode 2", &format!("{show}/Episode_02"));
        assert!(detail(&show, Some(2), &[a.clone(), b]).is_err());
        a[2] = Some("3".into());
        assert!(detail(&show, Some(2), &[a]).is_err());
    }

    #[test]
    fn retain_only_declared_audio_without_inventing_subtitle_files() {
        assert_eq!(
            audio("Episode 3 [English Dub] 720p"),
            (Some("dub"), Some("en"))
        );
        assert_eq!(audio("Episode 3 [Dual Audio]"), (Some("dual"), None));
        assert_eq!(audio("[Sub] 1080p"), (Some("sub"), None));
        assert_eq!(audio("[English Dub] [Spanish Dub]"), (None, None));
        assert_eq!(audio("Episode 3"), (None, None));
    }

    #[test]
    fn exposes_only_the_selected_clear_files_without_downloading_them() {
        let mut protected = anchor("1080p", "https://video.example.org/locked.mp4");
        protected[3] = Some("true".into());
        let rows = [
            anchor("Episode 12 1080p", "https://video.example.org/other.mp4"),
            anchor("Unknown", "https://video.example.org/embed.html"),
            protected,
            anchor("Episode 2 720p", "https://video.example.org/episode-2.mp4"),
            anchor("Episode 2 720p", "https://backup.example.org/episode-2.mp4"),
        ];
        let mut links = Links::default();
        files(Some(2), &rows, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert_ne!(tracks[0].key, tracks[1].key);
        assert!(
            tracks
                .iter()
                .all(|t| t.label == "720p" && !t.download && !t.cast)
        );
        assert!(matches!(
            files(Some(2), &rows[..3], &mut Links::default()),
            Err(Failure::Unavailable)
        ));
    }
}
