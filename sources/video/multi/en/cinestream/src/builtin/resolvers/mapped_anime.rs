// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX v487 (13903aa1) CineStreamExtractors.invokeReanime (3702),
//! invokeAnidb (3866), invokeAnimetoshoHttp (1606).
//! The resolver cannot perform a crosswalk, infer a numeric ID, or authorize
//! a second service. Enter only with the reviewed mapping for this episode.
use super::{anime_choices::Servers, anime_direct as direct, anizone, collect, get};
use crate::renditions;
use omnira_source_sdk::{
    capabilities::Failure,
    host::{html, utilities},
    templates::playback::Links,
};
use serde_json::{Value, json};

pub(super) const REANIME: &str = "https://reanime.to";
pub(super) const ANIDB: &str = "https://anidb.app";
pub(super) const TOSHO: &str = "https://animetosho.xyz";

struct Selection<'a> {
    episode: u32,
    mapped: u32,
    language: Option<&'a str>,
}

impl<'a> Selection<'a> {
    fn parse(key: &str, id: &'a str) -> Result<Self, Failure> {
        let tag = match key {
            "reanime" => ":anilist:",
            "anidb" => ":anidbepisode:",
            "animetoshohttp" => ":anizipeid:",
            _ => return Err(Failure::Unsupported),
        };
        let (native, bound) = id.split_once(tag).ok_or(Failure::Unsupported)?;
        let episode = direct::episode(native)?.ok_or(Failure::Unsupported)?;
        let (number, language) = if key == "anidb" {
            let (number, lang) = bound.split_once(':').ok_or(Failure::InvalidResponse)?;
            if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|c| c.is_ascii_lowercase()) {
                return Err(Failure::InvalidResponse);
            }
            (number, Some(lang))
        } else {
            (bound, None)
        };
        let mapped = direct::positive(number).ok_or(Failure::InvalidResponse)?;
        Ok(Self {
            episode,
            mapped,
            language,
        })
    }

    fn accepts(&self, url: &str) -> Option<u64> {
        let id = direct::media_id(url)?;
        let file = url.split('?').next()?.rsplit('/').next()?;
        direct::same_episode(file, Some(self.episode)).then_some(id)
    }

    fn verify(&self, row: &Value) -> Result<(), Failure> {
        if !direct::clear(row) || row.get("success").is_some_and(|v| v != true) {
            return Err(Failure::Unavailable);
        }
        if row
            .get("episodeNumber")
            .is_some_and(|v| direct::number(v) != Some(self.episode))
        {
            return Err(Failure::Stale);
        }
        Ok(())
    }
}

pub(super) fn document(url: &str) -> Result<Value, Failure> {
    let text = get(url)?;
    if text.len() > 256 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    serde_json::from_str(&text).map_err(|_| Failure::InvalidResponse)
}

fn reanime(
    selection: &Selection<'_>,
    body: &Value,
    links: &mut Links,
    options: &mut Servers,
) -> Result<(), Failure> {
    selection.verify(body)?;
    if !super::film::public(body) || body["success"] != true {
        return Err(Failure::Unavailable);
    }
    if body
        .get("anilistId")
        .is_some_and(|n| direct::number(n) != Some(selection.mapped))
    {
        return Err(Failure::Stale);
    }
    let servers = body["servers"]
        .as_array()
        .filter(|s| s.len() <= 64)
        .ok_or(Failure::InvalidResponse)?;
    let mut rows = Vec::new();
    for item in servers {
        if !super::film::public(item) || selection.verify(item).is_err() {
            continue;
        }
        let (Some(name), Some(edition), Some(url)) = (
            item["serverName"].as_str().and_then(direct::code),
            item["dataType"].as_str().and_then(direct::edition),
            item["dataLink"].as_str(),
        ) else {
            continue;
        };
        // A player/extractor URL is not a media file. No page follow-ups,
        // challenge helpers, required client headers or protected payloads.
        if anizone::preview(name)
            || !direct::same_episode(name, Some(selection.episode))
            || item
                .get("anilistId")
                .is_some_and(|n| direct::number(n) != Some(selection.mapped))
        {
            continue;
        }
        let Ok(until) = super::film::deadline(&[body, item]) else {
            continue;
        };
        if options.offer(
            url,
            selection.episode,
            Some(name),
            Some(edition),
            until,
            item["quality"].as_str(),
        ) {
            continue;
        }
        let Some(id) = selection.accepts(url) else {
            continue;
        };
        rows.push(json!({"id":id,"url":url,"server":name,"edition":edition,
            "quality":item["quality"],"title":url.split('?').next().and_then(|s|s.rsplit('/').next()),
            "expiresAt":until}));
    }
    collect(&rows, &[], links)
}

// A supplied AniDB episode is a provider ID, not the index of an element
// in the response and not an AniZip or Kitsu numeric identifier.
fn anidb_language(selection: &Selection<'_>, body: &Value) -> Result<String, Failure> {
    selection.verify(body)?;
    if body
        .get("episodeId")
        .is_some_and(|v| direct::number(v) != Some(selection.mapped))
    {
        return Err(Failure::Stale);
    }
    let language = selection.language.ok_or(Failure::InvalidResponse)?;
    let rows = body["languages"]
        .as_array()
        .filter(|v| v.len() <= 48)
        .ok_or(Failure::InvalidResponse)?;
    let mut selected = None;
    for row in rows {
        if row["code"].as_str() != Some(language) {
            continue;
        }
        selection.verify(row)?;
        let value = row["embed_url"].as_str().ok_or(Failure::InvalidResponse)?;
        let path = value.strip_prefix(ANIDB).unwrap_or(value);
        let tail = path.strip_prefix('/').ok_or(Failure::Permission)?;
        if tail.len() > 512
            || tail.split('/').any(|p| {
                p.is_empty()
                    || p == "."
                    || p == ".."
                    || !p
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            })
            || anizone::preview(tail)
        {
            return Err(Failure::Permission);
        }
        if selected.replace(path).is_some_and(|old| old != path) {
            return Err(Failure::Stale);
        }
    }
    selected
        .map(|path| format!("{ANIDB}{path}"))
        .ok_or(Failure::Unavailable)
}

pub(super) fn anidb_episode(
    episode: u32,
    mapped: u32,
    language: Option<&str>,
    links: &mut Links,
) -> Result<(), Failure> {
    anidb(
        &Selection {
            episode,
            mapped,
            language,
        },
        links,
    )
}

// For an unqualified choice prefer original Japanese audio, then English,
// then an explicitly coded alternative. Never try another after a denial.
fn voice(body: &Value) -> Option<&str> {
    body["languages"]
        .as_array()
        .filter(|rows| rows.len() <= 48)?
        .iter()
        .filter(|row| direct::clear(row) && row["embed_url"].is_string())
        .filter_map(|row| row["code"].as_str())
        .filter(|code| {
            (2..=3).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase())
        })
        .min_by_key(|&code| {
            (
                match code {
                    "jpn" | "ja" => 0,
                    "eng" | "en" => 1,
                    _ => 2,
                },
                code,
            )
        })
}

fn anidb(selection: &Selection<'_>, links: &mut Links) -> Result<(), Failure> {
    let body = document(&format!(
        "{ANIDB}/api/frontend/episode/{}/languages",
        selection.mapped
    ))?;
    let language = selection
        .language
        .or_else(|| voice(&body))
        .ok_or(Failure::Unavailable)?;
    let chosen = Selection {
        episode: selection.episode,
        mapped: selection.mapped,
        language: Some(language),
    };
    let page = anidb_language(&chosen, &body)?;
    let html = get(&page)?;
    if html.len() > 256 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let lower = html.to_ascii_lowercase();
    if lower.matches("file:").count() != 1
        || [
            "widevine",
            "clearkey",
            "drm",
            "licenseurl",
            "authorization",
            "withcredentials",
            "requestheaders",
            "referer",
            "encrypted",
            "subscription",
            "<iframe",
            "captcha",
            "challenge",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return Err(Failure::Unavailable);
    }
    // CSX reads a literal file field. Accept one plain, unsigned HLS path
    // only, never evaluate code, decode a string or construct player headers.
    let paths = utilities::captures(
        &html,
        r#"(?:^|[,{]\s*)file:\s*'(https://[a-zA-Z0-9./_-]+\.m3u8)'\s*[,}]"#,
        1,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let [url] = paths.as_slice() else {
        return Err(Failure::Unavailable);
    };
    let id = selection.accepts(url).ok_or(Failure::Unavailable)?;
    let edition = if matches!(language, "eng" | "en") {
        "dub"
    } else {
        "sub"
    };
    collect(
        &[json!({"id":id,"url":url,"server":"Anidb","edition":edition,
        "lang":language,"format":"hls"})],
        &[],
        links,
    )
}

#[cfg(test)]
fn tosho_file(selection: &Selection<'_>, title: &str, label: &str, url: &str) -> Option<Value> {
    tosho_link(selection, title, label, url, &mut Servers::default())
}

fn tosho_link(
    selection: &Selection<'_>,
    title: &str,
    label: &str,
    url: &str,
    options: &mut Servers,
) -> Option<Value> {
    if title.is_empty()
        || url.len() > 4096
        || title.len() > 512
        || label.len() > 128
        || anizone::preview(title)
        || !direct::same_episode(title, Some(selection.episode))
        || !direct::same_episode(label, Some(selection.episode))
    {
        return None;
    }
    for value in [label, url, title] {
        let lower = value.to_ascii_lowercase();
        if [
            "torrent",
            "magnet",
            "usenet",
            ".nzb",
            "password",
            "premium",
            "encrypted",
        ]
        .iter()
        .any(|term| lower.contains(term))
        {
            return None;
        }
    }
    let lower = title.to_ascii_lowercase();
    let edition = if lower.contains("dual audio") {
        Some("dual")
    } else {
        lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .find_map(direct::edition)
    };
    if options.release(url, selection.episode, edition, title) {
        return None;
    }
    let id = selection.accepts(url)?;
    Some(json!({"id":id,"url":url,"server":"AnimeTosho","name":title,"edition":edition}))
}

fn tosho(
    selection: &Selection<'_>,
    links: &mut Links,
    options: &mut Servers,
) -> Result<(), Failure> {
    let body = get(&format!("{TOSHO}/episode/{}", selection.mapped))?;
    let doc = html::Node::parse(&body).map_err(|_| Failure::InvalidResponse)?;
    let rows = doc
        .select("div.home_list_entry")
        .map_err(|_| Failure::InvalidResponse)?;
    if rows.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    let mut streams = Vec::new();
    let mut remaining = 256;
    for row in rows {
        let Some(title) = row
            .select_first("div.link > a")
            .map_err(|_| Failure::InvalidResponse)?
            .and_then(|a| a.attr("title"))
        else {
            continue;
        };
        let files = row
            .select("div.links > a:not([hidden]):not([data-locked]):not([data-premium]):not([data-token]):not([data-headers]):not([data-drm]):not([data-protected]):not([data-private])")
            .map_err(|_| Failure::InvalidResponse)?;
        if files.len() > remaining {
            return Err(Failure::InvalidResponse);
        }
        remaining -= files.len();
        for file in files {
            let Some(url) = file.attr("href") else {
                continue;
            };
            if let Some(item) = tosho_link(selection, &title, &file.text(), &url, options)
                && renditions::offered(
                    std::slice::from_ref(&item),
                    &[renditions::candidate(&url).ok_or(Failure::Permission)?],
                )
            {
                streams.push(item);
            }
        }
    }
    collect(&streams, &[], links)
}

pub(super) fn resolve(key: &str, id: &str, links: &mut Links) -> Result<(), Failure> {
    selected(key, id, links, &mut Servers::default())
}

pub(super) fn selected(
    key: &str,
    id: &str,
    links: &mut Links,
    options: &mut Servers,
) -> Result<(), Failure> {
    let selection = Selection::parse(key, id)?;
    match key {
        "reanime" => {
            let reply = document(&format!(
                "{REANIME}/api/flix/{}/{}",
                selection.mapped, selection.episode
            ))?;
            reanime(&selection, &reply, links, options)
        }
        "anidb" => anidb(&selection, links),
        "animetoshohttp" => tosho(&selection, links, options),
        _ => Err(Failure::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    #[test]
    fn mapping_domains_never_fall_back_to_kitsu_or_another_episode_id() {
        for key in ["anidb", "reanime", "animetoshohttp"] {
            assert!(Selection::parse(key, "kitsu:42:2").is_err());
            assert!(Selection::parse(key, "kitsu:42:2:anilist:7300:extra").is_err());
            assert!(Selection::parse(key, "kitsu:42:anilist:7300").is_err());
        }
        assert!(Selection::parse("anidb", "kitsu:42:2:anizipeid:99").is_err());
        assert!(Selection::parse("animetoshohttp", "kitsu:42:2:anidbepisode:99:eng").is_err());
    }

    #[test]
    fn server_callbacks_never_turn_an_embed_or_a_challenge_into_media() {
        let s = Selection::parse("reanime", "kitsu:42:2:anilist:7300").unwrap();
        let mut links = Links::default();
        let body = json!({"success":true,"anilistId":7300,"servers":[
            {"serverName":"Rose","dataType":"Sub","dataLink":"https://a.example.org/ep2.m3u8"},
            {"serverName":"Blue","dataType":"DUB","dataLink":"https://b.example.org/ep2.mp4","quality":"720p"},
            {"serverName":"Wrapper","dataType":"sub","dataLink":"https://a.example.org/embed/p30"},
            {"serverName":"Other","dataType":"sub","dataLink":"https://a.example.org/ep22.mp4"},
            {"serverName":"Blocked","dataType":"dub","dataLink":"https://a.example.org/ep2.mp4","drm":true}
        ]});
        reanime(&s, &body, &mut links, &mut Servers::default()).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].edition.as_deref(), Some("dub"));
        assert_eq!(tracks[1].label, "720p");
        assert!(tracks.iter().all(|t| !t.cast && !t.download));
        assert!(
            reanime(
                &s,
                &json!({"success":false}),
                &mut Links::default(),
                &mut Servers::default()
            )
            .is_err()
        );
    }

    #[test]
    fn mapped_releases_do_not_lose_direct_media_or_delegate_a_denied_row() {
        let selection = Selection::parse("reanime", "kitsu:42:2:anilist:7300").unwrap();
        let body = json!({"success":true,"anilistId":7300,"episodeNumber":2,"servers":[
            {"serverName":"Blue","dataType":"sub","dataLink":"https://a.example.org/ep2.m3u8"},
            {"serverName":"East","dataType":"dub","dataLink":"https://send.now/River03","expiresAt":300},
            {"serverName":"West","dataType":"sub","dataLink":"https://vidoza.net/embed-River009.html"},
            {"serverName":"Stale","dataType":"dub","episodeNumber":3,"dataLink":"https://send.now/River04"},
            {"serverName":"Denied","dataType":"sub","dataLink":"https://send.now/River05","isPremium":true}
        ]});
        let mut links = Links::default();
        let mut servers = Servers::default();
        reanime(&selection, &body, &mut links, &mut servers).unwrap();
        let groups = servers
            .segments(links.segment(Edition::anime(), "renditions"), true, true)
            .unwrap();
        assert_eq!(groups.len(), 1);
        let [file, east, west] = groups[0].tracks.as_slice() else {
            panic!()
        };
        assert!(file.adaptive);
        assert_eq!(east.label, "East / SendNow");
        assert_eq!(east.expires_at, Some(300));
        assert_eq!(east.edition.as_deref(), Some("dub"));
        assert_eq!(west.label, "West / Vidoza");
    }

    #[test]
    fn chosen_voice_and_same_origin_are_required_before_opening_an_embed() {
        let selection = Selection::parse("anidb", "kitsu:42:2:anidbepisode:93:eng").unwrap();
        let rows = json!({"episodeId":93,"languages":[
            {"code":"jpn","embed_url":"/view/8"},
            {"code":"eng","embed_url":"/view/9"}
        ]});
        assert_eq!(voice(&rows), Some("jpn"));
        assert_eq!(
            anidb_language(&selection, &rows).unwrap(),
            format!("{ANIDB}/view/9")
        );
        for bad in [
            "//other.example.org/frame",
            "/../view/8",
            "https://anidb.app.other.example.org/",
        ] {
            let doc = json!({"languages":[{"code":"eng","embed_url":bad}]});
            assert!(matches!(
                anidb_language(&selection, &doc),
                Err(Failure::Permission)
            ));
        }
        assert!(matches!(
            anidb_language(&selection, &json!({"episodeId":95})),
            Err(Failure::Stale)
        ));
    }

    #[test]
    fn only_selected_clear_http_releases_may_be_proposed() {
        let s = Selection::parse("animetoshohttp", "kitsu:42:2:anizipeid:93").unwrap();
        let url = "https://a.example.org/ep2.mp4";
        for (title, label) in [
            ("Ep22", "Direct"),
            ("Ep2", "Torrent"),
            ("Ep2", "Magnet"),
            ("Ep2", "Premium"),
        ] {
            assert!(tosho_file(&s, title, label, url).is_none());
        }
        let item = tosho_file(&s, "Episode 2 [Dual Audio] 1080p", "Public", url).unwrap();
        assert_eq!(item["edition"], "dual");
    }
}
