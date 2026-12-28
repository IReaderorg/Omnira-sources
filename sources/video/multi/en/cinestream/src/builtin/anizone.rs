// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStream v487 (13903aa1), ProviderRegistry.p_anizone and
//! CineStreamExtractors.invokeAnizone. Only resolve a selected episode.
use omnira_source_sdk::{capabilities::Failure, host::utilities, templates::playback::Links};
use serde_json::{Value, json};

pub(super) const ORIGIN: &str = "https://anizone.to";
type Row = Vec<Option<String>>;

fn normalized(title: &str) -> Option<String> {
    if title.len() > 512 || !title.chars().any(char::is_alphanumeric) {
        return None;
    }
    // Preserve punctuation, edition qualifiers and season numbers.
    Some(title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase())
}

fn preview(value: &str) -> bool {
    value.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| {
        ["trailer", "teaser", "preview", "pv"]
            .iter()
            .any(|marker| part.eq_ignore_ascii_case(marker))
    })
}

fn work_slug(href: &str) -> Result<&str, Failure> {
    let slug = href
        .strip_prefix(ORIGIN)
        .unwrap_or(href)
        .strip_prefix("/anime/")
        .ok_or(Failure::Permission)?;
    let slug = slug.strip_suffix('/').unwrap_or(slug);
    if !(1..=256).contains(&slug.len())
        || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || preview(slug)
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(slug)
}

fn episode_page(title: &str, episode: u32, rows: &[Row]) -> Result<String, Failure> {
    let mut selected = None;
    for row in rows {
        let [text, label, href] = row.as_slice() else {
            return Err(Failure::InvalidResponse);
        };
        let name = text.as_deref().filter(|s| !s.trim().is_empty()).or(label.as_deref());
        if name.and_then(normalized).as_deref() != Some(title) {
            continue;
        }
        let slug = work_slug(href.as_deref().ok_or(Failure::InvalidResponse)?)?;
        if selected.is_some_and(|prior| prior != slug) {
            // A remake, dub or other release cannot be chosen by row order.
            return Err(Failure::Unavailable);
        }
        selected = Some(slug);
    }
    let slug = selected.ok_or(Failure::Unavailable)?;
    Ok(format!("{ORIGIN}/anime/{slug}/{episode}"))
}

fn media_url(page: &str, src: &str) -> Option<String> {
    if src.is_empty()
        || src.len() > 4096
        || src.contains(['#', '\\'])
        || src.chars().any(|c| c.is_control() || c.is_whitespace())
        || preview(src)
    {
        return None;
    }
    // Only construct the reference here. collect and the host review
    // direct media separately. Never GET an embedded URL as a lookup.
    if src.starts_with("https://") {
        return Some(src.to_owned());
    }
    let url = utilities::join(page, src).ok()?;
    url.starts_with("https://").then_some(url)
}

fn player(page: &str, episode: u32, players: &[Row]) -> Result<Value, Failure> {
    let [row] = players else {
        return Err(Failure::Unavailable);
    };
    let [Some(src), number, mime, title, kind, class, trailer, teaser, drm] = row.as_slice() else {
        return Err(Failure::InvalidResponse);
    };
    if number.as_deref().is_some_and(|n| n.parse::<u32>() != Ok(episode))
        || [title, kind, class, mime].iter().any(|v| v.as_deref().is_some_and(preview))
        || [trailer, teaser, drm].iter().any(|v| {
            v.as_deref().is_some_and(|flag| !matches!(flag, "0" | "false"))
        })
    {
        return Err(Failure::Unavailable);
    }
    let url = media_url(page, src).ok_or(Failure::Unavailable)?;
    // CSX describes the untyped player as HLS. Do not infer a resolution.
    let mut stream = json!({"url":url, "server":"AniZone"});
    if let Some(mime) = mime.as_deref().filter(|s| !s.is_empty()) {
        stream["format"] = json!(mime);
    } else {
        let path = src.split('?').next().unwrap_or_default();
        let leaf = path.rsplit('/').next().unwrap_or_default();
        if !leaf.contains('.') || leaf.to_ascii_lowercase().ends_with(".m3u8") {
            stream["format"] = json!("hls");
        }
    }
    Ok(stream)
}

fn caption(page: &str, row: &Row) -> Option<Value> {
    let [Some(src), kind, lang, label, mime] = row.as_slice() else {
        return None;
    };
    if kind.as_deref().is_some_and(|k| {
        !k.eq_ignore_ascii_case("captions") && !k.eq_ignore_ascii_case("subtitles")
    }) {
        return None;
    }
    let url = media_url(page, src)?;
    let language = lang.as_deref().filter(|s| !s.is_empty()).or(label.as_deref());
    Some(json!({"url": url, "id": label, "lang": language, "format": mime}))
}

pub(super) fn resolve(title: &str, episode: u32, links: &mut Links) -> Result<(), Failure> {
    let title = title.trim();
    let name = normalized(title).ok_or(Failure::InvalidResponse)?;
    if !(1..=999_999).contains(&episode) || preview(title) {
        return Err(Failure::Unavailable);
    }
    let search = utilities::query(&format!("{ORIGIN}/anime"), "search", title)
        .map_err(|_| Failure::InvalidResponse)?;
    let results = utilities::html_rows(
        &super::get(&search)?,
        "div.truncate > a",
        &[("", ""), ("", "title"), ("", "href")],
        128,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let page = episode_page(&name, episode, &results)?;
    let html = super::get(&page)?;
    let players = utilities::html_rows(
        &html,
        "media-player",
        &[
            ("", "src"), ("", "data-episode"), ("", "type"), ("", "title"),
            ("", "data-type"), ("", "class"), ("", "data-trailer"),
            ("", "data-preview"), ("", "data-drm"),
        ],
        2,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let stream = player(&page, episode, &players)?;
    let captions = utilities::html_rows(
        &html,
        "track[src]",
        &[("", "src"), ("", "kind"), ("", "srclang"), ("", "label"), ("", "type")],
        64,
    )
    .map_err(|_| Failure::InvalidResponse)?
    .iter()
    .filter_map(|row| caption(&page, row))
    .collect::<Vec<_>>();
    super::collect(&[stream], &captions, links)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(title: &str, href: &str) -> Row {
        vec![Some(title.into()), None, Some(href.into())]
    }

    #[test]
    fn exact_unique_work_and_selected_episode_are_required() {
        let mut rows = vec![
            result("Lost Moon II", "/anime/sequel"),
            result("  LOST   Moon ", "/anime/moon"),
            result("Lost Moon", &format!("{ORIGIN}/anime/moon/")),
        ];
        assert_eq!(
            episode_page("lost moon", 17, &rows).unwrap(),
            format!("{ORIGIN}/anime/moon/17")
        );
        assert!(episode_page("lost", 17, &rows).is_err());
        rows.push(result("Lost Moon", "/anime/remake"));
        assert!(episode_page("lost moon", 17, &rows).is_err());
        for href in [
            "//other.test/anime/x",
            "/anime/../x",
            "/anime/x%2Fy",
            "/anime/x?episode=2",
            "/anime/x-trailer",
        ] {
            assert!(episode_page("lost moon", 17, &[result("Lost Moon", href)]).is_err());
        }
    }

    #[test]
    fn player_must_be_unique_and_captions_are_separate() {
        let page = "https://operator.test/anime/moon/17";
        let mut row = vec![None; 9];
        row[0] = Some("https://media.test/main.m3u8".into());
        row[1] = Some("17".into());
        let one = std::slice::from_ref(&row);
        let stream = player(page, 17, one).unwrap();
        assert_eq!(stream["format"], "hls");
        assert_eq!(stream["server"], "AniZone");
        assert!(stream.get("quality").is_none());
        assert!(player(page, 16, one).is_err());
        assert!(player(page, 17, &[row.clone(), row.clone()]).is_err());
        row[3] = Some("Episode preview".into());
        assert!(player(page, 17, &[row]).is_err());
        let mut text = vec![
            Some("https://media.test/captions.vtt".into()),
            Some("subtitles".into()),
            Some("en".into()),
            Some("English".into()),
            None,
        ];
        assert_eq!(caption(page, &text).unwrap()["lang"], "en");
        text[1] = Some("metadata".into());
        assert!(caption(page, &text).is_none());
    }
}
