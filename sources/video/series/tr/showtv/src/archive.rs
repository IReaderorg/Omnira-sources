// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded episode inventories for single-origin public broadcasters.
#[path = "html.rs"]
mod html;
use crate::{ORIGINS, catalog::get, direct};
pub use html::*;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
};
use std::collections::BTreeMap;

pub struct Episode {
    path: String,
    label: String,
    season: u32,
    number: u32,
    // Some programme pages are themselves the episode. Reuse only the
    // document read during this request's fresh inventory, never a handle.
    pub programme: Option<String>,
}

pub fn episode(link: &str, title: Option<String>, season: u32, n: u32) -> Option<Episode> {
    let path = if let Some(bare) = link.strip_suffix("-video.htm") {
        format!("{}-video.htm", path(bare)?)
    } else {
        path(link)?.to_owned()
    };
    if (n == 0 && title.is_none()) || preview(&path) || title.as_deref().is_some_and(preview) {
        return None;
    }
    let path = if link.ends_with('/') {
        format!("{path}/")
    } else {
        path
    };
    Some(Episode {
        path,
        label: title
            .filter(|s| s.len() <= 200)
            .unwrap_or_else(|| format!("{n}. Bölüm")),
        season,
        number: n,
        programme: None,
    })
}

// The episode path may be long. The tag is only an identity check; selected
// requests must re-read the series, never fetch a path provided by a handle.
fn tag(ep: &Episode) -> String {
    let stamp = ep.path.bytes().fold(0xcbf29ce484222325u64, |n, b| {
        (n ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("s{}e{}-{stamp:016x}", ep.season, ep.number)
}

fn ordered(entries: Vec<Episode>) -> Result<Vec<Episode>, Failure> {
    let mut by_number = BTreeMap::<_, Episode>::new();
    for e in entries {
        if let Some(prev) = by_number.get(&(e.season, e.number)) {
            if prev.path != e.path {
                return Err(Failure::InvalidResponse);
            }
            continue;
        }
        by_number.insert((e.season, e.number), e);
    }
    if by_number.len() > 512 {
        return Err(Failure::InvalidResponse);
    }
    Ok(by_number.into_values().collect())
}

fn build(work: &str, entries: &[Episode], cursor: Option<&str>) -> Result<Page, Failure> {
    let start = match cursor {
        None => 0,
        Some(c) => entries
            .iter()
            .position(|e| tag(e) == c)
            .map(|i| i + 1)
            .filter(|&n| n < entries.len() && n % 128 == 0)
            .ok_or(Failure::Stale)?,
    };
    let end = entries.len().min(start + 128);
    let items = entries[start..end]
        .iter()
        .map(|ep| {
            let id = tag(ep);
            direct::Item {
                handle: format!("{}.{}", id, work.replace('/', ".")),
                key: id,
                number: ep.number,
                season: ep.season,
                label: ep.label.clone(),
            }
        })
        .collect();
    direct::page(
        work,
        items,
        (end < entries.len()).then(|| tag(&entries[end - 1])),
        ORIGINS[0],
    )
}

pub fn index(req: &Request, key: &str) -> Result<Page, Failure> {
    build(key, &ordered(crate::episodes(key)?)?, req.cursor.as_deref())
}

fn selection(handle: &str) -> Result<(&str, String), Failure> {
    let (id, encoded) = handle.split_once('.').ok_or(Failure::InvalidResponse)?;
    let parent = encoded.replace('.', "/");
    if !direct::slug(id, 48) || path(&format!("/{parent}")) != Some(parent.as_str()) {
        return Err(Failure::InvalidResponse);
    }
    crate::identify(&parent)?;
    Ok((id, parent))
}

fn caption_url(raw: &str, page: &str) -> Option<String> {
    if raw.starts_with("https://") {
        // direct::emit validates external sidecars independently.
        return Some(raw.to_owned());
    }
    if raw.starts_with('/') {
        return direct::home_href(raw);
    }
    if raw.contains(':') {
        return None;
    }
    let folder = page.rsplit_once('/')?.0;
    direct::home_href(&format!(
        "/{folder}/{}",
        raw.strip_prefix("./").unwrap_or(raw)
    ))
}

pub fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "series", |s, links| {
        let (id, parent) = selection(s)?;
        let episodes = ordered(crate::episodes(&parent)?)?;
        let chosen = episodes
            .into_iter()
            .find(|ep| tag(ep) == id)
            .ok_or(Failure::Stale)?;
        let body = match chosen.programme {
            Some(doc) if chosen.path == parent => doc,
            Some(_) => return Err(Failure::InvalidResponse),
            None => get(&format!("{}/{}", ORIGINS[0], chosen.path))?,
        };
        let streams = crate::streams(&body)?;
        if streams.is_empty() {
            return Err(Failure::Unavailable);
        }
        let mut captions = vec![];
        // A caption must belong to this player. A page containing multiple
        // video elements may also contain unrelated previews.
        if body.to_ascii_lowercase().contains("<track") {
            let players = rows(&body, "video", &[("", "src"), ("source[src]", "src")])?;
            if let [player] = players.as_slice()
                && value(player, &[0, 1]).is_none_or(|src| streams.iter().any(|v| v["url"] == src))
            {
                for row in rows(
                    &body,
                    "video track[src]",
                    &[("", "src"), ("", "srclang"), ("", "label"), ("", "kind")],
                )?
                .iter()
                .take(32)
                {
                    let Some(kind) = value(row, &[3]) else {
                        continue;
                    };
                    if !matches!(kind.to_ascii_lowercase().as_str(), "captions" | "subtitles") {
                        continue;
                    }
                    if let Some(url) = value(row, &[0]).and_then(|s| caption_url(&s, &chosen.path))
                    {
                        captions.push(serde_json::json!({"url":url,"lang":value(row,&[1]),"label":value(row,&[2])}));
                    }
                }
            }
        }
        direct::emit(&streams, &captions, links)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caption_paths_stay_with_the_selected_episode() {
        assert_eq!(
            caption_url("./tr.vtt", "show/2/izle"),
            Some(format!("{}/show/2/tr.vtt", ORIGINS[0]))
        );
        for bad in [
            "../unsafe.vtt",
            "//outside.test/file.vtt",
            "http://other.test/file.vtt",
            "javascript:evil",
        ] {
            assert!(caption_url(bad, "show/2/izle").is_none());
        }
    }
    fn sample(n: u32) -> Episode {
        episode(&format!("/fixture/{n}-bolum"), Some("Bölüm".into()), 1, n).unwrap()
    }
    #[test]
    fn same_origin_only_and_no_teasers() {
        for p in [
            "//outside.test/film",
            "https://other.test/show",
            "/x/%2fadmin",
            "/watch?q=1",
            "/a/../b",
            "/a#link",
        ] {
            assert!(path(p).is_none());
        }
        assert!(episode("/full", Some("Fragman".into()), 1, 1).is_none());
        assert!(episode("/full/tanitim", None, 1, 1).is_none());
        assert!(selection("s1e1...other").is_err());
    }
    #[test]
    fn refreshed_inventory_rejects_ambiguous_or_replaced_episodes() {
        let entries = ordered(vec![sample(2), sample(1), sample(1)]).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].label, "Bölüm");
        let changed = episode("/other", None, 1, 1).unwrap();
        assert_ne!(tag(&entries[0]), tag(&changed));
        assert!(ordered(vec![changed, sample(1)]).is_err());
    }
    #[test]
    fn paged_index_does_not_leak_urls_or_authorize_saving() {
        let eps: Vec<_> = (1..=129).map(sample).collect();
        let page = build("example", &eps, None).unwrap();
        assert_eq!(page.work.parts.len(), 128);
        let next = build("example", &eps, page.next_cursor.as_deref()).unwrap();
        let track = &next.work.parts[0].segments[0].tracks[0];
        assert!(track.url.is_none() && !track.download && !track.cast);
        assert_eq!(next.work.parts[0].key, tag(&eps[128]));
        assert_eq!(
            build("example", &eps[..128], page.next_cursor.as_deref()).err(),
            Some(Failure::Stale)
        );
    }
}
