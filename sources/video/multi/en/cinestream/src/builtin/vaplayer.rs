// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStream v487, invokeVaPlayer. Only the selected, public GET is
//! supported. No third-party Referer or client headers are sent or replayed.
use super::resolvers::film;
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use serde_json::{Value, json};

pub(super) const ORIGIN: &str = "https://streamdata.vaplayer.ru";

use super::{ImdbTarget as Target, coordinate};

impl Target<'_> {
    fn url(&self) -> String {
        let root = format!("{ORIGIN}/api.php?imdb={}", self.imdb);
        match self.episode {
            None => format!("{root}&type=movie"),
            Some((s, e)) => format!("{root}&type=tv&season={s}&episode={e}"),
        }
    }

    // The API can omit its optional identity echo. Never accept a conflicting
    // title, partial episode pair or an episode returned for a film.
    fn matches(&self, data: &Value) -> bool {
        let omitted = |field: &Value| field.is_null() || field.as_str() == Some("");
        if !omitted(&data["imdb_id"]) && data["imdb_id"].as_str() != Some(self.imdb) {
            return false;
        }
        let number = |value: &Value| {
            value.as_str().and_then(coordinate).or_else(|| {
                u32::try_from(value.as_u64()?)
                    .ok()
                    .filter(|v| (1..=999_999).contains(v))
            })
        };
        match (&data["season"], &data["episode"], self.episode) {
            (s, e, _) if omitted(s) && omitted(e) => true,
            (s, e, Some((season, episode))) => {
                number(s) == Some(season) && number(e) == Some(episode)
            }
            _ => false,
        }
    }
}

fn url<'a>(target: &Target<'_>, value: &'a Value) -> Option<&'a str> {
    let raw = value.as_str()?;
    if raw.len() > 4096
        || raw.contains(['#', '\\'])
        || raw.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let (host, path) = raw.strip_prefix("https://")?.split_once('/')?;
    let path = path.split('?').next()?;
    (!host.is_empty()
        && !host.contains(['@', '?', '%'])
        && !path.is_empty()
        && !film::player_origin(raw)
        && !film::named_page(raw)
        && target.permits_media("", &path.replace("%20", " ")))
    .then_some(raw)
}

fn rows<'a>(body: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    body[key].as_array().into_iter().flatten().take(128)
}

fn normalize(target: &Target<'_>, body: &Value) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    let status = &body["status_code"];
    if !status.is_null() {
        match status.as_u64().or_else(|| status.as_str()?.parse().ok()) {
            Some(200) => {}
            Some(401) => return Err(Failure::Authentication),
            Some(402) => return Err(Failure::Subscription),
            Some(403) => return Err(Failure::Permission),
            Some(404 | 410) => return Err(Failure::Removed),
            Some(429) => return Err(Failure::RateLimited),
            Some(451) => return Err(Failure::Region),
            _ => return Err(Failure::Unavailable),
        }
    }
    let data = &body["data"];
    if !film::public(body) || !film::public(data) {
        return Err(Failure::Unavailable);
    }
    let filename = data["file_name"].as_str().filter(|s| s.len() <= 512);
    if !target.matches(body)
        || !target.matches(data)
        || filename.is_some_and(|name| !target.permits_media(name, ""))
    {
        return Err(Failure::Stale);
    }
    let until = film::deadline(&[body, data])?;
    let mut streams = Vec::new();
    for raw in rows(data, "stream_urls").filter_map(|v| url(target, v)) {
        let path = raw.split('?').next().unwrap_or_default();
        let leaf = path.rsplit('/').next().unwrap_or_default();
        // CSX passes stream_urls to its HLS handler. Retain recognized direct
        // suffixes and let the host handle adaptive playlists after review.
        // The common rendition owner extracts only quality tokens from
        // these inputs. Neither file name becomes a track ID or UI title.
        let mut stream = json!({
            "url": raw, "server": "VaPlayer", "name": leaf, "title": filename, "expiresAt": until
        });
        if crate::renditions::playlist_endpoint(raw) {
            stream["format"] = json!("hls");
        }
        streams.push(stream);
    }
    if streams.is_empty() {
        return Err(Failure::Unavailable);
    }
    let captions = rows(body, "default_subs")
        .filter(|row| film::public(row) && target.matches(row))
        .filter_map(|row| {
            let raw = url(target, &row["url"])?;
            if row["label"]
                .as_str()
                .is_some_and(|s| s.len() > 512 || !target.permits_media(s, ""))
            {
                return None;
            }
            let expires = film::deadline(&[row]).ok()?.into_iter().chain(until).min();
            let label = |key: &str| row[key].as_str().filter(|s| !s.is_empty() && s.len() <= 48);
            let name = label("label").or_else(|| label("lang"));
            Some(
                json!({"url":raw, "lang":label("lang"), "lang_code":label("code"), "label":name,
                "format":row["format"], "type":row["type"], "mimeType":row["mimeType"],
                "contentType":row["contentType"], "isM3U8":row["isM3U8"],
                "server":row["server"], "edition":row["edition"],
                "expiresAt":expires}),
            )
        })
        .collect();
    Ok((streams, captions))
}

pub(super) fn resolve(target: Target<'_>, links: &mut Links) -> Result<(), Failure> {
    let raw = super::get(&target.url())?;
    let body = serde_json::from_str(&raw).map_err(|_| Failure::InvalidResponse)?;
    let (streams, captions) = normalize(&target, &body)?;
    super::collect(&streams, &captions, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    #[test]
    fn accepts_only_an_explicit_imdb_film_or_episode() {
        assert_eq!(
            Target::parse("tt0012").unwrap().url(),
            format!("{ORIGIN}/api.php?imdb=tt0012&type=movie")
        );
        assert_eq!(
            Target::parse("tt12:3:7").unwrap().url(),
            format!("{ORIGIN}/api.php?imdb=tt12&type=tv&season=3&episode=7")
        );
        for id in [
            "tt",
            "kitsu:12:3",
            "tt12&other=1",
            "tt12:3",
            "tt12:1:2:3",
            "tt12:0:2",
            "tt12:3:+7",
        ] {
            assert!(Target::parse(id).is_none());
        }
    }

    #[test]
    fn refused_or_mismatched_results_never_offer_links() {
        let target = Target::parse("tt12:2:5").unwrap();
        let mut body = json!({
            "status_code":"403","data":{"stream_urls":["https://cdn.test/video.mp4"]}
        });
        assert_eq!(normalize(&target, &body).unwrap_err(), Failure::Permission);
        body["status_code"] = json!(200);
        body["data"]["imdb_id"] = json!("tt13");
        assert_eq!(normalize(&target, &body).unwrap_err(), Failure::Stale);
        body["data"]["imdb_id"] = json!("tt12");
        body["data"]["season"] = json!(2);
        body["data"]["episode"] = json!("6");
        assert_eq!(normalize(&target, &body).unwrap_err(), Failure::Stale);
        body["data"]["episode"] = json!("5");
        body["data"]["drm"] = json!(true);
        assert_eq!(normalize(&target, &body).unwrap_err(), Failure::Unavailable);
    }

    #[test]
    fn reject_foreign_media_and_keep_the_earliest_caption_deadline() {
        let target = Target::parse("tt12:2:5").unwrap();
        let mut body = json!({
            "expiresAt": 2100000000,
            "data":{"stream_urls":[
                "https://cdn.test/s02e05/master.m3u8?v=1",
                "https://cdn.test/s02e06/master.m3u8",
                "https://gdflix.io/drive/ep5.mp4"
            ]},
            "default_subs":[
                {"url":"https://cc.test/ep5.vtt","lang":"en","expires_at":2000000000},
                {"url":"https://cc.test/ep50.vtt","lang":"de"},
                {"url":"https://cc.test/fr.vtt","lang":"fr","season":1,"episode":5},
                {"url":"https://cc.test/it.vtt","lang":"it","locked":true}
            ]
        });
        let (streams, captions) = normalize(&target, &body).unwrap();
        assert_eq!((streams.len(), captions.len()), (1, 1));
        assert_eq!(streams[0]["expiresAt"], 2100000000);
        assert_eq!(captions[0]["expiresAt"], 2000000000);
        for name in ["sample.720p", "river.S02E50.720p"] {
            body["data"]["file_name"] = json!(name);
            assert_eq!(normalize(&target, &body).unwrap_err(), Failure::Stale);
        }
    }

    #[test]
    fn episode_mirrors_keep_distinct_keys_across_reordering_and_url_renewal() {
        let target = Target::parse("tt12:1:1").unwrap();
        let resolve = |urls: &[&str]| {
            let body = json!({
                "status_code": 200,
                "data": {
                    "imdb_id": "tt12", "season": "01", "episode": 1,
                    "file_name": "river.720p", "stream_urls": urls
                }
            });
            let (streams, captions) = normalize(&target, &body).unwrap();
            let mut links = Links::default();
            super::super::collect(&streams, &captions, &mut links).unwrap();
            links.segment(Edition::series(), "main").unwrap().tracks
        };

        let first = resolve(&[
            "https://a.test/master.m3u8?v=1",
            "https://a.test/master.m3u8?v=1",
            "https://b.test/master.m3u8?v=1",
            "https://127.0.0.1/master.m3u8",
        ]);
        let renewed = resolve(&[
            "https://b.test/master.m3u8?v=2",
            "https://a.test/master.m3u8?v=2",
        ]);
        assert_eq!(first.len(), 2);
        assert_eq!(renewed.len(), 2);
        assert_ne!(first[0].key, first[1].key);
        assert_eq!(first[0].key, renewed[1].key);
        assert_eq!(first[1].key, renewed[0].key);
        assert_eq!(
            renewed[0].url.as_deref(),
            Some("https://b.test/master.m3u8?v=2")
        );
        assert!(first.iter().all(|track| {
            track.label == "720p" && track.adaptive && !track.download && !track.cast
        }));
    }

    #[test]
    fn direct_variants_and_default_captions_survive_bad_siblings() {
        let target = Target::parse("tt12:2:5").unwrap();
        let body = json!({
            "status_code":"200",
            "data":{"imdb_id":"tt12","season":"2","episode":5,"stream_urls":[
                "http://cdn.test/wrong.mp4","https://cdn.test/master.m3u8",
                "https://cdn.test/720p.mp4","https://user@cdn.test/other.mp4"
            ]},
            "default_subs":[
                {"url":"https://cdn.test/en.vtt","code":"en"},
                {"url":"https://cdn.test/fr.srt","lang":"fr"},
                {"url":"https://cdn.test/private.srt","headers":{}}
            ]
        });
        let (streams, captions) = normalize(&target, &body).unwrap();
        let mut links = Links::default();
        crate::renditions::collect(&streams, &captions, &["https://cdn.test"], &mut links).unwrap();
        let tracks = links.segment(Edition::series(), "main").unwrap().tracks;
        assert_eq!(tracks.len(), 4);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].label, "720p");
        assert_eq!(tracks[2].language.as_deref(), Some("en"));
        assert_eq!(tracks[3].language.as_deref(), Some("fr"));
        assert!(tracks.iter().all(|track| !track.download && !track.cast));
    }
}
