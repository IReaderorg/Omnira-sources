// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1, invokeJust4Anime (4543–4619). Use only a crosswalk
//! reviewed with the selected Kitsu work. No fallback to its numeric ID.
use super::anime_direct::{self, clear, code, number, positive};
use crate::renditions;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Segment},
    host::settings,
    templates::{extractor, media::Edition, playback::Links},
};
use serde_json::{Value, json};

pub(super) const ORIGIN: &str = "https://api.just4anime.online";

struct Selection<'a> {
    server: Option<(&'a str, &'static str)>,
    anilist: u32,
    episode: u32,
}

struct Server {
    code: String,
    kind: &'static str,
    episode_id: Option<String>,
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

impl<'a> Selection<'a> {
    fn parse(id: &'a str) -> Result<Self, Failure> {
        let (kitsu, mapped) = id.split_once(":anilist:").ok_or(Failure::Unsupported)?;
        // A server choice can only narrow what the availability reply
        // offers. Never forward a user-provided server code without that reply.
        let (mapped, server) = match mapped.split_once(":server:") {
            Some((work, pair)) => {
                let (name, tag) = pair.split_once(':').ok_or(Failure::InvalidResponse)?;
                let name = code(name).ok_or(Failure::InvalidResponse)?;
                let tag = kind(tag).ok_or(Failure::InvalidResponse)?;
                (work, Some((name, tag)))
            }
            None => (mapped, None),
        };
        Ok(Self {
            server,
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

    fn declared(&self, doc: &Value) -> Result<Vec<Server>, Failure> {
        let data = data(doc)?;
        self.check_work(data)?;
        let servers = data["servers"]
            .as_array()
            .filter(|v| v.len() <= 64)
            .ok_or(Failure::InvalidResponse)?;
        // Sort public pairs independently of callback order. The single-
        // choice path and the negotiated path share the same validation.
        let mut available = std::collections::BTreeMap::new();
        for row in servers {
            let Some(provider) = row["code"].as_str().and_then(code) else {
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
                id => Some(id.as_str().and_then(code).ok_or(Failure::InvalidResponse)?),
            };
            let Some(types) = row["types"].as_array().filter(|v| v.len() <= 16) else {
                continue;
            };
            for tag in types.iter().filter_map(|v| kind(v.as_str()?)) {
                if self
                    .server
                    .is_some_and(|selected| selected != (provider, tag))
                {
                    continue;
                }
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
        if available.is_empty() {
            return Err(if self.server.is_some() {
                Failure::Stale
            } else {
                Failure::Unavailable
            });
        }
        Ok(available
            .into_iter()
            .map(|((_, provider, kind), id)| Server {
                code: provider.into(),
                kind,
                episode_id: id.map(str::to_owned),
            })
            .collect())
    }

    fn choose(&self, doc: &Value) -> Result<Server, Failure> {
        self.declared(doc)?
            .into_iter()
            .next()
            .ok_or(Failure::Unavailable)
    }

    fn availability(&self) -> String {
        format!("{ORIGIN}/api/v1/meta/availability/{}/servers", self.anilist)
    }

    fn editions(
        &self,
        mut get: impl FnMut(&str) -> Result<Value, Failure>,
    ) -> Result<Vec<Segment>, Failure> {
        if self.server.is_some() {
            return Err(Failure::InvalidResponse);
        }
        let servers = self.declared(&get(&self.availability())?)?;
        // Prefer a distinct available voice or subtitle mode before more
        // mirrors of the same edition. Availability consumes one of four GETs.
        let mut seen = std::collections::BTreeSet::new();
        let mut alternates = Vec::new();
        for (i, server) in servers.iter().enumerate() {
            if seen.insert(server.kind) {
                alternates.push(i);
            }
        }
        let mut groups = Vec::new();
        let mut error = Failure::Unavailable;
        for index in alternates
            .iter()
            .copied()
            .chain((0..servers.len()).filter(|i| !alternates.contains(i)))
            .take(3)
        {
            let server = &servers[index];
            let doc = match get(&self.sources_url(server)) {
                Ok(value) => value,
                Err(Failure::Removed) => continue,
                Err(reason) => {
                    error = reason;
                    break;
                }
            };
            // Never follow a denial, session request or restricted envelope.
            if let Err(reason) = data(&doc) {
                error = reason;
                break;
            }
            let mut links = Links::default();
            if let Err(reason) = self.collect(server, &doc, &mut links) {
                error = reason;
                if matches!(reason, Failure::Unavailable | Failure::Removed) {
                    continue;
                }
                break;
            }
            let key = format!("{}.{}", server.code, server.kind);
            let mut segment = links.segment(Edition::anime(), &key)?;
            for track in &mut segment.tracks {
                track.key = format!("{key}.{}", track.key);
            }
            groups.push(segment);
        }
        if groups.is_empty() {
            return Err(error);
        }
        // Share the original 64-track response budget across successful
        // groups. Redistribute unused slots while keeping sidecar room.
        let mut remaining = 64;
        let mut count = groups.len();
        for group in &mut groups {
            let quota = remaining / count;
            if group.tracks.len() > quota {
                let captions = group.tracks.iter().filter(|t| t.kind == "subtitle").count();
                let mut video_slots = quota - captions.min(quota / 2);
                group.tracks.retain(|track| {
                    if track.kind != "video" {
                        return true;
                    }
                    if video_slots == 0 {
                        return false;
                    }
                    video_slots -= 1;
                    true
                });
                group.tracks.truncate(quota);
            }
            remaining -= group.tracks.len();
            count -= 1;
        }
        Ok(groups)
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
            let variant = row["server"]
                .as_str()
                .and_then(code)
                .filter(|s| {
                    s.len() + server.code.len() <= 60 && !s.eq_ignore_ascii_case(&server.code)
                })
                .map(|s| format!("{} / {s}", server.code));
            let name = variant.as_deref().unwrap_or(&server.code);
            let mut stream = json!({"url":url,"id":id,"quality":row["quality"],
                "server":name,"edition":server.kind,"format":format});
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
                let label = row["language"].as_str().and_then(renditions::caption_label);
                let lang = row["lang"]
                    .as_str()
                    .and_then(anime_direct::language)
                    .or_else(|| label.and_then(anime_direct::language))
                    .unwrap_or("und");
                let expires = row.get("expiresAt").or_else(|| row.get("expires_at"));
                Some(json!({"url":url, "id":id, "lang":lang, "label":label,
                    "format":row["format"],"expiresAt":expires}))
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

pub(crate) fn grouped(request_data: &Request, id: &str) -> Result<Page, Failure> {
    if !crate::STEPS.supported() || !crate::EDITIONS.supported() {
        return Err(Failure::Unsupported);
    }
    if settings::get("playback.provider").as_deref() != Some("just4anime") {
        return Err(Failure::Permission);
    }
    let selected = Selection::parse(id)?;
    extractor::respond(request_data, |key, cursor| {
        if cursor.is_some() {
            return Err(Failure::Stale);
        }
        let edition = Edition::anime();
        let part = edition.part("selection", "CineStream", selected.editions(request)?);
        Ok(Page {
            work: edition.work(key, "CineStream", vec![part]),
            next_cursor: None,
        })
    })
}

pub(super) fn resolve(id: &str, links: &mut Links) -> Result<(), Failure> {
    let selected = Selection::parse(id)?;
    let server = selected.choose(&request(&selected.availability())?)?;
    let sources = request(&selected.sources_url(&server))?;
    selected.collect(&server, &sources, links)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({"success":true,"data":{"animeId":"7300","servers":[
            {"hasEpisode":true,"code":"dub","types":["dub"]},
            {"hasEpisode":false,"code":"missing","types":["sub"]},
            {"hasEpisode":true,"code":"short","totalEpisodes":1,"types":["sub"]},
            {"hasEpisode":true,"code":"alpha","totalEpisodes":20,"types":["h-sub","sub"]}
        ]}})
    }

    #[test]
    fn named_editions_share_one_lookup_and_keep_caption_sets_separate() {
        let selected = Selection::parse("kitsu:42:2:anilist:7300").unwrap();
        let mut urls = Vec::new();
        let parts = selected
            .editions(|url| {
                urls.push(url.to_owned());
                match urls.len() {
                    1 => Ok(sample()),
                    2 => Ok(json!({"data":{"episode":{"number":2},"type":"sub",
                    "sources":[{"url":"https://a.example.org/ep2.mp4","quality":"720p"}],
                    "subtitles":[{"url":"https://a.example.org/sub.vtt","lang":"en"}]}})),
                    3 => Err(Failure::Removed),
                    4 => Ok(json!({"data":{"episode":{"number":2},"type":"dub",
                    "sources":[{"url":"https://b.example.org/ep2.mp4","quality":"720p"}],
                    "subtitles":[{"url":"https://b.example.org/sub.vtt","lang":"de"}]}})),
                    _ => panic!("exceeded selected lookup"),
                }
            })
            .unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(urls.len(), 4);
        assert_eq!(parts[0].key, "alpha.sub");
        assert_eq!(parts[1].key, "dub.dub");
        assert_eq!(parts[0].tracks[1].language.as_deref(), Some("en"));
        assert_eq!(parts[1].tracks[1].language.as_deref(), Some("de"));
        assert_ne!(parts[0].tracks[0].key, parts[1].tracks[0].key);
    }

    #[test]
    fn preserve_earlier_media_but_stop_on_denial_and_never_expand_a_pinned_pair() {
        let mut count = 0;
        let selected = Selection::parse("kitsu:42:2:anilist:7300").unwrap();
        let parts = selected
            .editions(|_| {
                count += 1;
                match count {
                    1 => Ok(sample()),
                    2 => Ok(json!({"data":{"episode":{"number":2},"type":"sub",
                    "sources":[{"url":"https://a.example.org/ep2.mp4"}]}})),
                    3 => Err(Failure::Verification),
                    _ => panic!("no follow-up after verification"),
                }
            })
            .unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(count, 3);
        let chosen = Selection::parse("kitsu:42:2:anilist:7300:server:dub:dub").unwrap();
        assert!(matches!(
            chosen.editions(|_| panic!("explicit choice")),
            Err(Failure::InvalidResponse)
        ));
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
    fn edition_and_server_are_bound_to_the_reviewed_availability() {
        let chosen = Selection::parse("kitsu:42:2:anilist:7300:server:dub:dub").unwrap();
        let server = chosen.choose(&sample()).unwrap();
        assert_eq!(server.code, "dub");
        assert_eq!(server.kind, "dub");
        for changed in ["missing:sub", "dub:sub", "alpha:dub"] {
            let id = format!("kitsu:42:2:anilist:7300:server:{changed}");
            let request = Selection::parse(&id).unwrap();
            assert!(matches!(request.choose(&sample()), Err(Failure::Stale)));
        }
        assert!(Selection::parse("kitsu:42:2:anilist:7300:server:x&num=4:sub").is_err());
        let mut links = Links::default();
        let doc = json!({"data":{"episode":{"number":2},"type":"dub","isDub":true,
            "sources":[{"url":"https://a.example.org/ep2.mp4","quality":"720p","server":"north"},
                       {"url":"https://b.example.org/ep2.mp4","quality":"1080p","server":"west"}],
            "subtitles":[{"url":"https://cc.example.org/fr.vtt","language":"French"}]}});
        chosen.collect(&server, &doc, &mut links).unwrap();
        let tracks = links.segment(Edition::anime(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 3);
        assert_eq!(tracks[0].server.as_deref(), Some("dub / north"));
        assert_eq!(tracks[1].server.as_deref(), Some("dub / west"));
        assert_eq!(tracks[0].edition.as_deref(), Some("dub"));
        assert_eq!(tracks[2].language.as_deref(), Some("fr"));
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
