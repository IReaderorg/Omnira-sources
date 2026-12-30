// SPDX-License-Identifier: GPL-3.0-or-later
//! Bind each choice to an explicit work and season tab before resolving it.
use super::{Genio, public};
use omnira_regional_video::{
    episode, media,
    web::{Episode, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure, content::Track, host::html::Node, templates::media::Edition,
};
use std::collections::BTreeSet;

#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod routes;

fn coordinate(value: &str, prefix: char) -> Option<u32> {
    let n = episode::number(value.strip_prefix(prefix)?)?;
    (format!("{prefix}{n}") == value).then_some(n)
}

pub(super) fn work(target: &str) -> Option<&str> {
    if Genio::kind(target) == Ok("movie") {
        return Some(target);
    }
    let (s, rest) = target.split_once('/')?;
    let (e, path) = rest.split_once('/')?;
    coordinate(s, 's')?;
    coordinate(e, 'e')?;
    (Genio::kind(path) == Ok("series")).then_some(path)
}

fn select(row: &Node, css: &str, limit: usize) -> Result<Vec<Node>> {
    let nodes = row.select(css).map_err(|_| Failure::InvalidResponse)?;
    if nodes.len() > limit {
        return Err(Failure::InvalidResponse);
    }
    Ok(nodes)
}

fn offer(
    url: &str,
    label: &str,
    frame: bool,
    scope: episode::Coordinates,
    edition: Edition<'_>,
) -> Option<Track> {
    if !public(label)
        || !public(url)
        || url.contains(['?', '#', '@', '%', '\\'])
        || url.contains("..")
        || !episode::agrees(scope, &[label, episode::filename(url)])
    {
        return None;
    }
    let host = url.strip_prefix("https://")?.split_once('/')?.0;
    // These named branches have their own player protocols. Never
    // reinterpret an unsupported player page as a file, even with a suffix.
    if [
        "dropload",
        "dr0pstream",
        "supervideo",
        "mixdrop",
        "streamhg",
        "guardahd",
        "youtube",
        "youtu.be",
    ]
    .iter()
    .any(|s| host.to_ascii_lowercase().contains(s))
    {
        return None;
    }
    let words = label.to_ascii_lowercase();
    let italian = words
        .split(|c: char| !c.is_alphanumeric())
        .any(|s| matches!(s, "ita" | "italiano"));
    let sub = words
        .split(|c: char| !c.is_alphanumeric())
        .any(|s| matches!(s, "sub" | "subbed" | "subita"));
    let (spoken, multi) = media::audio_hint(label);
    let audio = if !multi && !sub && italian && spoken.is_none() {
        Some("it")
    } else {
        spoken
    };
    let mut track = if routes::public_player_origin(url) {
        let mut choice = routes::public_player_for(url, edition)?;
        media::describe_choice(&mut choice, label, "Multi Audio");
        choice
    } else {
        if frame || !url.ends_with(".mp4") && !url.ends_with(".m3u8") {
            return None;
        }
        let server = host.replace('.', "-");
        media::video(
            url,
            None,
            Genio::NAME,
            media::quality(label),
            None,
            audio,
            media::label(&server)?,
        )?
    };
    if let Some(tag) = audio {
        track.language = Some(tag.to_owned())
    }
    if multi {
        track.edition = Some("Multi Audio".into())
    } else if sub && (italian || words.contains("subita")) {
        track.edition = Some("Sub ITA".into())
    }
    Some(track)
}

fn restricted(doc: &Node) -> Result<BTreeSet<String>> {
    // A public-looking URL inside a restricted wrapper is not an offer.
    // Treat the same URL elsewhere on the page as ambiguous too.
    let mut denied = BTreeSet::new();
    let blocked = "template,noscript,[hidden],[disabled],[srcdoc],[aria-hidden=true],[aria-disabled=true],[data-drm],[data-license],[data-private],[data-encrypted],[data-key],[data-auth],[data-referrer],[data-referer],[data-cookie],[data-headers],[data-premium],[data-token],[data-signed],[data-locked],[data-protected],[data-expiry],[data-expires],.premium,.locked,.private";
    for wrapper in select(doc, blocked, 128)? {
        for node in select(&wrapper, "[data-link],iframe[src]", 64)?
            .into_iter()
            .chain([wrapper])
        {
            if let Some(url) = node.attr("data-link").or_else(|| node.attr("src")) {
                denied.insert(url.trim().to_owned());
            }
        }
    }
    Ok(denied)
}

fn choices(
    container: &Node,
    denied: &BTreeSet<String>,
    scope: episode::Coordinates,
    edition: Edition<'_>,
) -> Result<Vec<Track>> {
    let selector = if scope.0.is_some() {
        ".mirrors a[data-link]"
    } else {
        "div.player_sist iframe[src], a[data-link], button[data-link], div[data-link], li[data-link], span[data-link]"
    };
    let mut seen = BTreeSet::new();
    let mut tracks = vec![];
    for node in select(container, selector, 64)? {
        if node.attr("class").is_some_and(|c| !public(&c)) {
            continue;
        }
        let data = node.attr("data-link");
        let frame = data.is_none();
        let Some(url) = data.or_else(|| node.attr("src")) else {
            continue;
        };
        if denied.contains(url.trim()) {
            continue;
        }
        let label = [
            Some(node.text()),
            node.attr("title"),
            node.attr("data-quality"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        if let Some(track) = offer(url.trim(), label.trim(), frame, scope, edition)
            && seen.insert(track.key.clone())
        {
            tracks.push(track);
        }
    }
    Ok(tracks)
}

fn numbered(label: &str, prefix: &str) -> Option<u32> {
    let label = label.trim();
    episode::number(label).or_else(|| {
        let (word, n) = label.split_once(char::is_whitespace)?;
        word.eq_ignore_ascii_case(prefix)
            .then(|| episode::number(n.trim()))
            .flatten()
    })
}

fn disabled(node: &Node) -> bool {
    [
        "disabled",
        "hidden",
        "data-premium",
        "data-locked",
        "data-private",
        "data-token",
        "data-auth",
        "data-protected",
        "data-drm",
        "data-license",
    ]
    .iter()
    .any(|attr| node.attr(attr).is_some())
        || ["aria-disabled", "aria-hidden"].iter().any(|attr| {
            node.attr(attr)
                .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        })
        || node.attr("class").is_some_and(|c| {
            c.split_whitespace()
                .any(|s| matches!(s, "premium" | "locked" | "private" | "disabled"))
        })
}

fn ordinal(season: u32, data: Option<&str>, label: &str) -> Result<u32> {
    let number = numbered(label, "Episodio");
    let Some(raw) = data.map(str::trim).filter(|v| !v.is_empty()) else {
        return number.ok_or(Failure::InvalidResponse);
    };
    let e = if let Some((s, e)) = raw.split_once(['x', 'X']) {
        if episode::number(s.trim()) != Some(season) {
            return Err(Failure::Stale);
        }
        e.trim()
    } else {
        raw
    };
    let e = episode::number(e).ok_or(Failure::InvalidResponse)?;
    if number.is_some_and(|n| n != e)
        || (number.is_none() && label.trim().to_ascii_lowercase().starts_with("episodio "))
    {
        return Err(Failure::Stale);
    }
    Ok(e)
}

pub(super) fn entries(path: &str, body: &str) -> Result<Vec<(Episode, Vec<Track>)>> {
    let doc = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
    let denied = restricted(&doc)?;
    if Genio::kind(path)? == "movie" {
        let tracks = choices(&doc, &denied, (None, None), Edition::movie())?;
        let entry = Episode {
            target: path.into(),
            title: "Film".into(),
            season: None,
            number: None,
        };
        return Ok(vec![(entry, tracks)]);
    }
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    let mut tabs = BTreeSet::new();
    for tab in select(&doc, ".tt_season ul li a[href]", 32)? {
        if disabled(&tab) {
            continue;
        }
        let Some(s) = numbered(&tab.text(), "Stagione") else {
            continue;
        };
        let href = tab.attr("href").ok_or(Failure::InvalidResponse)?;
        let Some(id) = href.strip_prefix('#').filter(|id| {
            (1..=64).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        }) else {
            continue;
        };
        if !tabs.insert(id.to_owned()) {
            return Err(Failure::Stale);
        }
        let panels = select(&doc, &format!("[id='{id}']"), 2)?;
        let [panel] = panels.as_slice() else {
            return Err(Failure::Stale);
        };
        for item in select(panel, "ul > li", 512)? {
            let Some(a) = item
                .select_first("a")
                .map_err(|_| Failure::InvalidResponse)?
            else {
                continue;
            };
            if disabled(&a) {
                continue;
            }
            let e = match ordinal(s, a.attr("data-num").as_deref(), &a.text()) {
                Ok(n) => n,
                Err(Failure::InvalidResponse) => continue,
                Err(err) => return Err(err),
            };
            if !seen.insert((s, e)) {
                return Err(Failure::Stale);
            }
            if seen.len() > 512 {
                return Err(Failure::InvalidResponse);
            }
            let title = a
                .attr("data-title")
                .filter(|v| {
                    !v.trim().is_empty() && v.len() < 50 && !v.chars().any(char::is_control)
                })
                .unwrap_or_else(|| format!("Episodio {e}"));
            if !public(&title) {
                continue;
            }
            let tracks = choices(&item, &denied, (Some(s), Some(e)), Edition::series())?;
            let entry = Episode {
                target: format!("s{s}/e{e}/{path}"),
                title,
                number: Some(e),
                season: Some((s, format!("Stagione {s}"))),
            };
            result.push((entry, tracks));
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_work_and_coordinates_only() {
        assert_eq!(work("s1/e2/serie-tv/fiume/"), Some("serie-tv/fiume/"));
        for wrong in [
            "s1/e02/serie-tv/fiume/",
            "s1/e2/film/fiume/",
            "serie-tv/fiume/",
            "s2/e1/serie-tv/../",
            "s1/e1/serie-tv/x?u=1",
        ] {
            assert!(work(wrong).is_none())
        }
        assert_eq!(ordinal(2, Some("2x03"), "3"), Ok(3));
        assert_eq!(ordinal(1, Some("2x03"), "3"), Err(Failure::Stale));
    }
    #[test]
    fn named_servers_and_foreign_episodes_stay_closed() {
        for url in [
            "https://supervideo.example.org/show.mp4",
            "https://cdn.example.org/S01E04.mp4",
            "https://cdn.example.org/S01E03.mp4?private=1",
            "https://vidoza.net/not-a-player.mp4",
        ] {
            assert!(offer(url, "ITA", false, (Some(1), Some(3)), Edition::series()).is_none());
        }
        let selected = offer(
            "https://cdn.example.org/S01E03.mp4",
            "ITA 720p",
            false,
            (Some(1), Some(3)),
            Edition::series(),
        )
        .expect("public episode file");
        assert_eq!(selected.language.as_deref(), Some("it"));
        assert_eq!(selected.label, "720p");
    }
}
