// SPDX-License-Identifier: GPL-3.0-or-later
//! Dailymotion public video catalog. See NOTICE for the reference call path.
use omnira_cloud_video::{Catalog, VideoSite, json, key, page, renditions, text};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::playback::Links,
};
use serde_json::{Value, json};

#[derive(Default)]
struct Dailymotion;

omnira_source_sdk::export_extended_source!(Catalog<Dailymotion>);

impl VideoSite for Dailymotion {
    const VERSION: u32 = 4;
    const KEY: &'static str = "dailymotion";
    const ID: &'static str = "org.omnira.en.dailymotion";
    const NAME: &'static str = "Dailymotion";
    const DESCRIPTION: &'static str = "Search and browse public Dailymotion videos. Load available player qualities and captions on selection.";
    const CATALOG: &'static str = "https://api.dailymotion.com";
    const SERVER: &'static str = "https://www.dailymotion.com";
    const LISTINGS: &'static [(&'static str, &'static str)] = &[("popular", "Popular")];
    fn valid_id(id: &str) -> bool {
        (2..=32).contains(&id.len())
            && id.starts_with(['k', 'x'])
            && id.bytes().all(|c| c.is_ascii_alphanumeric())
    }
    fn browse(_: &str, q: Option<&str>, number: u32) -> Result<BookPage, Failure> {
        let mut url = format!(
            "{}/videos?fields=id,title,thumbnail_360_url&limit=26&page={number}",
            Self::CATALOG
        );
        if let Some(q) = q {
            url.push_str("&search=");
            url.push_str(&encode_query_component(q));
        }
        feed(&json(&url)?)
    }
    fn details(id: &str) -> Result<BookDetails, Failure> {
        let url = format!(
            "{}/video/{id}?fields=id,title,description,thumbnail_720_url",
            Self::CATALOG
        );
        details(id, &json(&url)?)
    }
    fn resolve(id: &str, links: &mut Links) -> Result<(), Failure> {
        let url = format!("{}/player/metadata/video/{id}", Self::SERVER);
        let player = json(&url)?;
        // Some responses omit the ID. A conflicting public ID cannot
        // identify the item the reader selected, even with playable URLs.
        if !player["id"].is_null() && player["id"] != id {
            return Err(Failure::Stale);
        }
        metadata(&player, links)
    }
}

fn poster(v: &Value) -> Option<String> {
    let url = text(v, 2048)?;
    (renditions::candidate(url) == Some("https://s1.dmcdn.net")).then(|| url.to_owned())
}

fn feed(v: &Value) -> Result<BookPage, Failure> {
    let items = v["list"].as_array().ok_or(Failure::InvalidResponse)?;
    page::<Dailymotion>(
        items,
        "id",
        v["has_more"].as_bool().unwrap_or(items.len() == 26),
        |_, row| poster(&row["thumbnail_360_url"]),
    )
}

fn details(id: &str, row: &Value) -> Result<BookDetails, Failure> {
    if row["id"] != id {
        return Err(Failure::InvalidResponse);
    }
    Ok(BookDetails {
        key: key::<Dailymotion>(id),
        title: text(&row["title"], 512)
            .ok_or(Failure::InvalidResponse)?
            .to_owned(),
        description: text(&row["description"], 16_384).map(str::to_owned),
        author: None,
        cover_url: poster(&row["thumbnail_720_url"]),
        status: None,
        genres: Vec::new(),
    })
}

fn public(value: &Value) -> bool {
    renditions::direct(value) && [value, &value["behaviorHints"]].into_iter().all(|scope| {
        scope.is_null() || scope.as_object().is_some_and(|fields| {
            fields.iter().all(|(key, flag)| {
                flag.is_null() || flag.as_bool() == Some(false) || !matches!(
                    key.to_ascii_lowercase().as_str(),
                    "private" | "premium" | "paid" | "explicit" | "requireslogin"
                        | "requiresauth" | "protected" | "locked" | "restricted"
                )
            })
        })
    })
}

// A child quality or caption cannot outlive its containing player.
fn lifetime(row: &mut Value, scopes: &[&Value]) -> bool {
    let mut end: Option<u64> = None;
    for scope in scopes {
        for key in ["expiresAt", "expires_at"] {
            if scope[key].is_null() {
                continue;
            }
            let Some(time) = scope[key].as_u64().filter(|n| (1..=253_402_300_799).contains(n)) else {
                return false;
            };
            end = Some(end.map_or(time, |old| old.min(time)));
        }
    }
    if let Some(time) = end {
        row["expiresAt"] = time.into();
    }
    true
}

fn metadata(v: &Value, links: &mut Links) -> Result<(), Failure> {
    if !public(v)
        || !v["error"].is_null()
        || v["live_onair"] == true
    {
        return Err(Failure::Unavailable);
    }
    let choices = v["qualities"].as_object().ok_or(Failure::Unavailable)?;
    let mut streams = Vec::new();
    // Keep the adaptive list ahead of fixed choices. Retain restrictions
    // from each callback when attaching the reported quality.
    for (quality, values) in choices
        .iter()
        .filter(|(k, _)| *k == "auto")
        .chain(choices.iter().filter(|(k, _)| *k != "auto"))
        .take(24)
    {
        let h = quality
            .trim_end_matches('p')
            .parse::<u32>()
            .ok()
            .filter(|h| (1..=16384).contains(h));
        if quality != "auto" && h.is_none() {
            continue;
        }
        // Bound scanning separately from the number of alternatives offered.
        // Denied and missing callbacks should not consume all four slots.
        let start = streams.len();
        for entry in values.as_array().into_iter().flatten().take(32) {
            if streams.len() - start == 4 {
                break;
            }
            if !public(entry)
                || text(&entry["url"], 4096)
                    .and_then(renditions::candidate)
                    .is_none()
                || !entry.is_object()
            {
                continue;
            }
            let mut row = entry.clone();
            if !lifetime(&mut row, &[v, entry]) {
                continue;
            }
            if let Some(height) = h {
                if !entry["height"].is_null()
                    && entry["height"].as_u64().or_else(|| entry["height"].as_str()?.parse().ok()) != Some(u64::from(height))
                {
                    continue;
                }
                row["height"] = height.into()
            }
            streams.push(row);
        }
    }
    let mut captions = Vec::new();
    if public(&v["subtitles"])
        && v["subtitles"]["enable"] != false
        && let Some(groups) = v["subtitles"]["data"].as_object()
    {
        for (lang, group) in groups.iter().take(32) {
            if !public(group) {
                continue;
            }
            for url in group["urls"]
                .as_array()
                .into_iter()
                .flatten()
                .take(32)
                .filter_map(|x| text(x, 4096))
                .filter(|url| renditions::candidate(url).is_some())
                .take(4)
            {
                let mut row = json!({"url":url,"lang":lang});
                if let Some(label) = group["label"].as_str().and_then(renditions::caption_label) {
                    row["label"] = label.into();
                }
                if !lifetime(&mut row, &[v, &v["subtitles"], group]) {
                    continue;
                }
                if url
                    .split('?')
                    .next()
                    .is_some_and(|s| s.rsplit('/').next().is_some_and(|f| !f.contains('.')))
                {
                    row["format"] = "vtt".into();
                }
                captions.push(row);
            }
        }
    }
    renditions::proposals(&streams, &captions, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::{ExtendedSource, Source, content::Request, templates::media::Edition};

    #[test]
    fn player_and_subtitle_lifetimes_bound_each_public_variant() {
        let data = json!({
            "expiresAt":2000000000_u64,
            "qualities":{
                "auto":[{"url":"https://media.test/main.m3u8","expires_at":2100000000_u64}],
                "720":[{"url":"https://media.test/other.mp4","height":360}],
                "480":[{"url":"https://media.test/limited.mp4","behaviorHints":{"private":true}}]
            },
            "subtitles":{"expires_at":1900000000_u64,"data":{
                "en":{"urls":["https://media.test/en.vtt"],"expiresAt":2050000000_u64},
                "fr":{"urls":["https://media.test/fr.vtt"],"expires_at":"unknown"}
            }}
        });
        let mut links = Links::default();
        metadata(&data, &mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].expires_at, Some(2_000_000_000));
        assert_eq!(tracks[1].expires_at, Some(1_900_000_000));
    }

    #[test]
    fn cloudstream_home_skips_duplicate_ids_and_ignores_unreviewed_posters() {
        let r = json!({"id":"x901","title":"One","thumbnail_360_url":"https://unapproved.test/one.jpg"});
        let p = feed(&json!({"has_more":true,"list":[r,r,{"id":"x%2f","title":"Bad"}]}))
            .expect("valid feed");
        assert_eq!(p.books.len(), 1);
        assert!(p.has_next_page && p.books[0].cover_url.is_none());
        assert!(details("x901", &json!({"id":"x902","title":"Two"})).is_err());
    }
    #[test]
    fn opening_details_never_resolves_a_media_url() {
        let app = Catalog::<Dailymotion>::default();
        assert!(
            app.get_book_details("https://unrelated.test/video/x91")
                .is_err()
        );
        let req = Request {
            work_key: "video/x91".into(),
            ..Default::default()
        };
        let overview = app.content(&req).expect("offline catalog").work;
        let index = app.resolve(&req).expect("server").work;
        assert_eq!(overview.title, index.title);
        let track = &index.parts[0].segments[0].tracks[0];
        assert_eq!(
            track.deferred_key.as_deref(),
            Some("links.v1.builtin.dailymotion.movie.x91")
        );
        assert!(track.url.is_none() && !track.download);
        assert_eq!(
            index.metadata["omnira.playback.provider.dailymotion"].values["origin"],
            Dailymotion::SERVER
        );
    }
    #[test]
    fn caption_access_and_expiry_do_not_fall_through_to_the_public_video() {
        let player = json!({
            "qualities":{"auto":[{"url":"https://video.example.org/main.m3u8"}]},
            "subtitles":{"data":{
                "fr":{"label":"Français", "urls":["https://video.example.org/fr.vtt"], "expiresAt":2000000000_u64},
                "de":{"label":"Deutsch", "urls":["https://video.example.org/de.vtt"], "private":true}
            }}
        });
        let mut links = Links::default();
        metadata(&player, &mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[1].label, "Français");
        assert_eq!(tracks[1].expires_at, Some(2_000_000_000));
    }

    #[test]
    fn loader_keeps_public_qualities_and_subtitles_and_drops_restricted_items() {
        let mut links = Links::default();
        let player = json!({"qualities":{"auto":[{"url":"https://media.test/index.m3u8","type":"application/x-mpegURL"}],
            "720":[{"url":"https://media.test/720.mp4"}],"1080":[{"url":"https://media.test/p.mp4","drm":true}]},
            "subtitles":{"enable":true,"data":{"es":{"label":"Spanish","urls":["https://subs.test/lang.vtt"]}}}});
        metadata(&player, &mut links).expect("playback");
        let t = links
            .segment(Edition::movie(), "video")
            .expect("results")
            .tracks;
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].format.as_deref(), Some("hls"));
        assert_eq!(t[1].label, "720p");
        assert_eq!(t[2].language.as_deref(), Some("es"));
        assert_eq!(t[2].label, "Spanish");
        let mut denied = player;
        denied["error"] = json!({"title":"unavailable"});
        assert_eq!(
            metadata(&denied, &mut Links::default()),
            Err(Failure::Unavailable)
        );
    }
}
