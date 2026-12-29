// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1, invokeJust4Anime (4543–4619). Use only a crosswalk
//! reviewed with the selected Kitsu work. No fallback to its numeric ID.
use super::anime_direct;
use crate::renditions;
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use serde_json::{Value, json};

pub(super) const ORIGIN: &str = "https://api.just4anime.online";

struct Selection {
    anilist: u32,
    episode: u32,
}

struct Server {
    code: String,
    kind: &'static str,
    episode_id: Option<String>,
}

fn positive(raw: &str) -> Option<u32> {
    if !(1..=10).contains(&raw.len())
        || raw.starts_with('0')
        || !raw.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    raw.parse::<u32>().ok().filter(|v| *v <= i32::MAX as u32)
}

fn number(v: &Value) -> Option<u32> {
    v.as_str()
        .and_then(positive)
        .or_else(|| u32::try_from(v.as_u64()?).ok())
}

fn code(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| {
        (1..=40).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    })
}

fn clear(row: &Value) -> bool {
    row.is_object()
        && renditions::direct(row)
        && [
            "proxy",
            "proxied",
            "isProxied",
            "isEncrypted",
            "drmProtected",
            "requiresAuth",
            "isPremium",
            "subscriptionRequired",
            "loginRequired",
            "isLocked",
            "error",
        ]
        .iter()
        .all(|k| matches!(row[*k], Value::Null | Value::Bool(false)))
}

fn data(doc: &Value) -> Result<&Value, Failure> {
    if !doc.is_object() || !doc["data"].is_object() {
        return Err(Failure::InvalidResponse);
    }
    if doc.get("success").is_some_and(|ok| ok != true) || !clear(doc) || !clear(&doc["data"]) {
        return Err(Failure::Unavailable);
    }
    Ok(&doc["data"])
}

fn kind(raw: &str) -> Option<&'static str> {
    match raw {
        "sub" => Some("sub"),
        "h-sub" | "hsub" => Some("hsub"),
        "dub" => Some("dub"),
        _ => None,
    }
}

impl Selection {
    fn parse(id: &str) -> Result<Self, Failure> {
        let (kitsu, mapped) = id.split_once(":anilist:").ok_or(Failure::Unsupported)?;
        Ok(Self {
            episode: anime_direct::episode(kitsu)?.ok_or(Failure::Unsupported)?,
            anilist: positive(mapped).ok_or(Failure::InvalidResponse)?,
        })
    }

    fn check_work(&self, data: &Value) -> Result<(), Failure> {
        if !data["animeId"].is_null() && number(&data["animeId"]) != Some(self.anilist) {
            return Err(Failure::Stale);
        }
        Ok(())
    }

    fn choose(&self, doc: &Value) -> Result<Server, Failure> {
        let data = data(doc)?;
        self.check_work(data)?;
        let servers = data["servers"]
            .as_array()
            .filter(|v| v.len() <= 64)
            .ok_or(Failure::InvalidResponse)?;
        // One source lookup remains. Select a deterministic advertised pair,
        // never a fabricated default, and never retry another on denial.
        let mut available = std::collections::BTreeMap::new();
        for row in servers {
            let Some(provider) = code(&row["code"]) else {
                continue;
            };
            if !clear(row)
                || row["hasEpisode"] != true
                || self.check_work(row).is_err()
                || (!row["totalEpisodes"].is_null()
                    && number(&row["totalEpisodes"]).is_none_or(|n| n < self.episode))
            {
                continue;
            }
            let episode_id = match &row["episodeId"] {
                Value::Null => None,
                id => Some(code(id).ok_or(Failure::InvalidResponse)?),
            };
            let Some(types) = row["types"].as_array().filter(|v| v.len() <= 16) else {
                continue;
            };
            for tag in types.iter().filter_map(|v| kind(v.as_str()?)) {
                let rank = match tag {
                    "sub" => 0,
                    "hsub" => 1,
                    _ => 2,
                };
                if let Some(old) = available.insert((rank, provider, tag), episode_id)
                    && old != episode_id
                {
                    return Err(Failure::Stale);
                }
            }
        }
        let ((_, provider, kind), id) = available.into_iter().next().ok_or(Failure::Unavailable)?;
        Ok(Server {
            code: provider.into(),
            kind,
            episode_id: id.map(str::to_owned),
        })
    }

    fn sources_url(&self, server: &Server) -> String {
        format!(
            "{ORIGIN}/api/v1/meta/sources/{}?provider={}&num={}&type={}",
            self.anilist, server.code, self.episode, server.kind
        )
    }

    fn collect(&self, server: &Server, doc: &Value, links: &mut Links) -> Result<(), Failure> {
        let data = data(doc)?;
        self.check_work(data)?;
        let episode = &data["episode"];
        let dub = server.kind == "dub";
        if number(&episode["number"]) != Some(self.episode)
            || server
                .episode_id
                .as_ref()
                .is_some_and(|id| episode["id"].as_str() != Some(id.as_str()))
            || !data["type"].is_null() && data["type"].as_str().and_then(kind) != Some(server.kind)
            || !data["isDub"].is_null() && data["isDub"].as_bool() != Some(dub)
        {
            return Err(Failure::Stale);
        }
        if !clear(episode)
            || episode["title"]
                .as_str()
                .is_some_and(super::anizone::preview)
            || data["provider"]
                .as_str()
                .is_some_and(|name| name != server.code.as_str())
        {
            return Err(Failure::Unavailable);
        }
        let mut streams = Vec::new();
        for row in data["sources"].as_array().into_iter().flatten().take(128) {
            if !clear(row) || (!row["isDub"].is_null() && row["isDub"].as_bool() != Some(dub)) {
                continue;
            }
            let Some(url) = row["url"].as_str() else {
                continue;
            };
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
            if !anime_direct::same_episode(file, Some(self.episode)) {
                continue;
            }
            let format = match row["isM3U8"] {
                Value::Bool(true)
                    if row["format"].is_null()
                        || matches!(row["format"].as_str(), Some("hls" | "m3u8")) =>
                {
                    Some("hls")
                }
                Value::Bool(false) | Value::Null => row["format"].as_str(),
                _ => continue,
            };
            // Restrictions were checked on the original row. Forward expiry
            // without inheriting any embedded player, headers or proxy.
            let mut stream = json!({"url":url,"id":id,"quality":row["quality"],
                "server":server.code,"edition":server.kind,"format":format});
            if let Some(expiry) = row.get("expiresAt").or_else(|| row.get("expires_at")) {
                stream["expiresAt"] = expiry.clone();
            }
            streams.push(stream);
        }
        let captions = data["subtitles"]
            .as_array()
            .into_iter()
            .flatten()
            .take(64)
            .filter(|row| clear(row))
            .filter_map(|row| {
                let url = row["url"].as_str()?;
                let id = anime_direct::media_id(url)?;
                let mut cue = row.clone();
                cue["id"] = json!(id);
                Some(cue)
            })
            .collect::<Vec<_>>();
        super::collect(&streams, &captions, links)
    }
}

fn request(url: &str) -> Result<Value, Failure> {
    let body = super::get(url)?;
    if body.len() > 256 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    serde_json::from_str(&body).map_err(|_| Failure::InvalidResponse)
}

pub(super) fn resolve(id: &str, links: &mut Links) -> Result<(), Failure> {
    let selected = Selection::parse(id)?;
    let server = selected.choose(&request(&format!(
        "{ORIGIN}/api/v1/meta/availability/{}/servers",
        selected.anilist
    ))?)?;
    let sources = request(&selected.sources_url(&server))?;
    selected.collect(&server, &sources, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    fn sample() -> Value {
        json!({"success":true,"data":{"animeId":"7300","servers":[
            {"hasEpisode":true,"code":"dub","types":["dub"]},
            {"hasEpisode":false,"code":"missing","types":["sub"]},
            {"hasEpisode":true,"code":"short","totalEpisodes":1,"types":["sub"]},
            {"hasEpisode":true,"code":"alpha","totalEpisodes":20,"types":["h-sub","sub"]}
        ]}})
    }

    #[test]
    fn explicit_mapping_and_provider_coordinate_are_required() {
        let chosen = Selection::parse("kitsu:42:2:anilist:7300").unwrap();
        for bad in [
            "kitsu:42:2",
            "kitsu:42:anilist:7300",
            "kitsu:42:2:anilist:00",
            "kitsu:42:2:anilist:73/00",
            "tt42:2:anilist:7300",
            "kitsu:42:2:anilist:7300:2",
        ] {
            assert!(Selection::parse(bad).is_err());
        }
        let mut first = sample();
        let server = chosen.choose(&first).unwrap();
        assert_eq!(
            chosen.sources_url(&server),
            format!("{ORIGIN}/api/v1/meta/sources/7300?provider=alpha&num=2&type=sub")
        );
        first["data"]["servers"].as_array_mut().unwrap().reverse();
        assert_eq!(chosen.choose(&first).unwrap().code, "alpha");
        first["data"]["animeId"] = json!("42");
        assert!(matches!(chosen.choose(&first), Err(Failure::Stale)));
        let bad = json!({"success":true,"data":{"servers":[{"code":"x&num=4","hasEpisode":true,"types":["sub"]}]}});
        assert!(matches!(chosen.choose(&bad), Err(Failure::Unavailable)));
    }

    #[test]
    fn mismatched_returned_server_and_episode_ids_never_yield_links() {
        let chosen = Selection::parse("kitsu:42:2:anilist:7300").unwrap();
        let mut first = sample();
        first["data"]["servers"][3]["episodeId"] = json!("selected_02");
        let server = chosen.choose(&first).unwrap();
        let mut reply = json!({"data":{"episode":{"number":2,"id":"another"},"type":"sub","sources":[
            {"url":"https://video.example.org/video.mp4"}
        ]}});
        assert!(matches!(
            chosen.collect(&server, &reply, &mut Links::default()),
            Err(Failure::Stale)
        ));
        reply["data"]["episode"]["id"] = json!("selected_02");
        reply["data"]["provider"] = json!("different");
        assert!(matches!(
            chosen.collect(&server, &reply, &mut Links::default()),
            Err(Failure::Unavailable)
        ));
        reply["data"]["provider"] = json!("alpha");
        reply["data"]["isDub"] = json!(true);
        assert!(matches!(
            chosen.collect(&server, &reply, &mut Links::default()),
            Err(Failure::Stale)
        ));
    }

    #[test]
    fn exact_direct_selection_keeps_quality_and_captions_only() {
        let chosen = Selection::parse("kitsu:42:2:anilist:7300").unwrap();
        let server = chosen.choose(&sample()).unwrap();
        let mut second = json!({"success":true,"data":{"episode":{"number":2},"type":"sub","sources":[
            {"url":"https://video.example.org/master.m3u8","isM3U8":true},
            {"url":"https://video.example.org/file.mp4","quality":"720p"},
            {"url":"https://video.example.org/different.mp4","isDub":true},
            {"url":"https://video.example.org/locked.mp4","licenseUrl":"blocked"},
            {"url":"https://video.example.org/proxied.mp4","proxied":true},
            {"url":"https://video.example.org/ep20.mp4"},
            {"url":"https://video.example.org/path.m3u8","format":"mp4","isM3U8":true},
            {"url":"https://video.example.org/custom.mp4","headers":{"X-Test":"fixture"}}
        ], "subtitles":[{"url":"https://cc.example.org/en.vtt","lang":"en"},
            {"url":"https://cc.example.org/locked.srt","headers":{"X-Test":"fixture"}}],
        "iframe":[{"url":"https://player.example.org/frame"}]}});
        let mut links = Links::default();
        chosen.collect(&server, &second, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 3);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].label, "720p");
        assert_eq!(tracks[2].language.as_deref(), Some("en"));
        assert!(tracks.iter().all(|track| !track.cast && !track.download));
        second["data"]["episode"]["number"] = json!(12);
        assert!(matches!(
            chosen.collect(&server, &second, &mut Links::default()),
            Err(Failure::Stale)
        ));
        second["data"]["episode"]["number"] = json!(2);
        second["data"]["sources"] = json!([]);
        assert!(matches!(
            chosen.collect(&server, &second, &mut Links::default()),
            Err(Failure::Unavailable)
        ));
    }
}
