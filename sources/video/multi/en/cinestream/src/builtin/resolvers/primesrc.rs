// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1 invokePrimeSrc and PrimeSrcServer. Use the ordinary GET
//! contract only. Never invoke a challenge handler or forward a referrer.
use super::{ImdbTarget, catalog, film, film::public};
use crate::renditions;
use omnira_source_sdk::{capabilities::Failure, content::Track, templates::playback::Links};
use serde_json::Value;
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hasher};

pub(super) const KEY: &str = "primesrc";
pub(super) const ORIGIN: &str = "https://primesrc.me";

pub(super) fn offer(kind: &str, id: &str, mapped: Option<&str>) -> Result<Option<Track>, Failure> {
    let Some(identity) = (if kind == "anime" { mapped } else { Some(id) }) else {
        return Ok(None);
    };
    if !ImdbTarget::parse(identity).is_some_and(|target| target.supports(kind)) {
        return Ok(None);
    }
    let opaque = identity.replace(':', ".");
    let handle = if crate::STEPS.supported() {
        format!("builtin.{KEY}.steps.{kind}.many.{opaque}")
    } else {
        format!("builtin.{KEY}.{kind}.{opaque}")
    };
    Track::playback_server(KEY, "video", "PrimeSrc", &handle).map(Some)
}

fn listing(target: &ImdbTarget<'_>) -> String {
    let imdb = target.imdb;
    match target.episode {
        Some((s, e)) => format!("{ORIGIN}/api/v1/s?imdb={imdb}&season={s}&episode={e}&type=tv"),
        None => format!("{ORIGIN}/api/v1/s?imdb={imdb}&type=movie"),
    }
}

fn fetch(url: &str) -> Result<Value, Failure> {
    let reply = catalog::anonymous_get(url)?;
    if reply
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || reply.body.contains("<title>Just a moment...</title>")
        || reply.body.contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    let body = catalog::body(reply)?;
    if body.len() > 128 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    serde_json::from_str(&body).map_err(|_| Failure::InvalidResponse)
}

fn same_target(row: &Value, target: &ImdbTarget<'_>) -> bool {
    let matches = |v: &Value, n: Option<u32>| {
        v.is_null()
            || n.is_some_and(|n| v == n || v.as_str().and_then(super::coordinate) == Some(n))
    };
    ["imdb", "imdb_id"]
        .iter()
        .all(|f| row[*f].is_null() || row[*f] == target.imdb)
        && matches(&row["season"], target.episode.map(|p| p.0))
        && matches(&row["episode"], target.episode.map(|p| p.1))
}

// Only a single public server identifier can be reflected back into the
// provider's own selector parameter. No URL, extra fields or signed requests.
fn selector(server: &Value) -> Option<&str> {
    server["key"].as_str().filter(|s| {
        (1..=64).contains(&s.len())
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    })
}

fn file(mut row: Value, server: &Value) -> Option<Value> {
    if !public(&row) {
        return None;
    }
    let link = row["link"].take();
    let url = link.as_str()?;
    let origin = renditions::candidate(url)?;
    let path = url[origin.len()..].split('?').next()?;
    let name = path.rsplit('/').next()?;
    let ext = name.rsplit_once('.')?.1;
    if !["mp4", "m4v", "webm", "m3u8", "mpd"]
        .iter()
        .any(|v| ext.eq_ignore_ascii_case(v))
        || super::anizone::preview(path)
        || row.get("url").is_some_and(|v| !v.is_null() && *v != link)
    {
        return None;
    }
    let label = server["name"]
        .as_str()
        .and_then(renditions::caption_label)
        .filter(|v| v.len() <= 48 && v.chars().all(|c| c.is_alphanumeric() || " _-".contains(c)))
        .unwrap_or("PrimeSrc");
    let mut stable = DefaultHasher::new();
    stable.write(origin.as_bytes());
    stable.write_u8(0);
    stable.write(path.as_bytes());
    row["id"] = Value::from(stable.finish());
    row["server"] = Value::from(label);
    for field in ["quality", "lang", "language", "lang_code"] {
        if row[field].is_null() && !server[field].is_null() {
            row[field] = server[field].clone();
        }
    }
    row["name"] = Value::from(name);
    row["url"] = link;
    // The listing has no caption binding. Never import captions from an
    // unrelated player or a different title to fill that gap.
    row["subtitles"] = Value::Null;
    Some(row)
}

fn proposals(
    kind: &str,
    target: &ImdbTarget<'_>,
    attempts: usize,
    links: &mut Links,
    mut get: impl FnMut(&str) -> Result<Value, Failure>,
) -> Result<film::Choices, Failure> {
    let result = get(&listing(target))?;
    if !public(&result) {
        return Err(Failure::Unavailable);
    }
    if !same_target(&result, target) {
        return Err(Failure::Stale);
    }
    let servers = result["servers"]
        .as_array()
        .filter(|rows| rows.len() <= 128)
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    let mut choices = film::Choices::default();
    for server in servers {
        if seen.len() >= attempts.min(3) {
            break;
        }
        if !public(server) || !same_target(server, target) {
            continue;
        }
        let Some(key) = selector(server).filter(|key| seen.insert(*key)) else {
            continue;
        };
        let mut reply = match get(&format!("{ORIGIN}/api/v1/l?key={key}")) {
            Ok(reply) => reply,
            Err(Failure::Removed) => continue,
            // An unavailable mirror ends the lookup without discarding
            // prior answers. Network errors can include cancellation.
            Err(Failure::Unavailable) => break,
            Err(e) => return Err(e),
        };
        if !same_target(&reply, target) || reply.get("key").is_some_and(|k| k != key) {
            return Err(Failure::Stale);
        }
        if !public(&reply) {
            continue;
        }
        let Ok(until) = film::deadline(&[&result, server, &reply]) else {
            continue;
        };
        if let Some(url) = reply["link"].as_str()
            && (reply["url"].is_null() || reply["url"] == url)
            && choices.dispatch(url, kind, &[&reply, server, &result])
        {
            continue;
        }
        if let Some(expiry) = until {
            reply["expiresAt"] = Value::from(expiry);
        }
        // The rendition collector validates each callback and deduplicates
        // by language, edition, server and file. URLs alone lose variants.
        if let Some(row) = file(reply, server) {
            rows.push(row);
        }
    }
    choices.collect_files(&rows, links)
}

pub(super) fn resolve(kind: &str, id: &str, links: &mut Links) -> Result<(), Failure> {
    film::direct(routed(kind, id, links)?)
}

pub(super) fn routed(kind: &str, id: &str, links: &mut Links) -> Result<film::Choices, Failure> {
    let (attempts, raw) = match id.strip_prefix("many:") {
        Some(raw) if crate::STEPS.supported() => (3, raw),
        Some(_) => return Err(Failure::Unsupported),
        None => (1, id),
    };
    let target = ImdbTarget::parse(raw)
        .filter(|t| t.supports(kind))
        .ok_or(Failure::Unsupported)?;
    proposals(kind, &target, attempts, links, fetch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;
    use serde_json::json;

    fn collect(
        target: &ImdbTarget<'_>,
        attempts: usize,
        links: &mut Links,
        get: impl FnMut(&str) -> Result<Value, Failure>,
    ) -> Result<(), Failure> {
        let kind = if target.episode.is_some() {
            "series"
        } else {
            "movie"
        };
        film::direct(proposals(kind, target, attempts, links, get)?)
    }

    #[test]
    fn keep_each_public_resolver_only_after_all_scoped_answers() {
        let target = ImdbTarget::parse("tt1234").unwrap();
        let resolve = |secondary, links: &mut Links| {
            let mut replies = [
                Ok(json!({"servers":[{"key":"one"},{"key":"two"}]})),
                Ok(json!({"link":"https://videzz.net/embed-Library01.html"})),
                secondary,
            ]
            .into_iter();
            proposals("movie", &target, 2, links, |_| replies.next().unwrap())
        };
        for error in [
            Failure::RateLimited,
            Failure::Permission,
            Failure::Verification,
            Failure::Authentication,
            Failure::Subscription,
            Failure::Region,
            Failure::Network,
            Failure::InvalidResponse,
            Failure::Stale,
        ] {
            assert!(matches!(resolve(Err(error), &mut Links::default()), Err(e) if e == error));
        }
        let partial = resolve(Err(Failure::Unavailable), &mut Links::default()).unwrap();
        assert_eq!(partial.tracks.len(), 1);
        assert!(!partial.direct);
        let picked = resolve(Err(Failure::Removed), &mut Links::default()).unwrap();
        assert_eq!(picked.tracks.len(), 1);
        assert_eq!(
            picked.tracks[0].deferred_key.as_deref(),
            Some("extract/org.omnira.en.videzzpublic/public1.Library01")
        );
        let other = Ok(json!({"link":"https://videzz.net/embed-Library02.html"}));
        let two = resolve(other, &mut Links::default()).unwrap();
        assert_eq!(two.tracks.len(), 2);
        assert_ne!(two.tracks[0].key, two.tracks[1].key);
        assert_ne!(two.tracks[0].label, two.tracks[1].label);
        assert!(film::direct(two).is_err());
        let direct = Ok(json!({"link":"https://media.example.org/main.mp4"}));
        let mut links = Links::default();
        let mixed = resolve(direct, &mut links).unwrap();
        assert!(mixed.direct);
        assert_eq!(mixed.tracks.len(), 1);
        assert_eq!(mixed.tracks[0].key, picked.tracks[0].key);
        assert_eq!(
            links
                .segment(Edition::movie(), "main")
                .unwrap()
                .tracks
                .len(),
            1
        );
    }

    #[test]
    fn repeated_media_urls_are_validated_before_deduplicating_audio() {
        let target = ImdbTarget::parse("tt1234").unwrap();
        let mut replies = [
            json!({"servers":[{"key":"bad"},{"key":"de","lang":"de"},{"key":"it","lang":"it"}]}),
            json!({"link":"https://media.example.org/video.mp4","format":"hls"}),
            json!({"link":"https://media.example.org/video.mp4"}),
            json!({"link":"https://media.example.org/video.mp4"}),
        ]
        .into_iter();
        let mut links = Links::default();
        collect(&target, 3, &mut links, |_| Ok(replies.next().unwrap())).unwrap();
        let tracks = links.segment(Edition::movie(), "main").unwrap().tracks;
        let [de, it] = tracks.as_slice() else {
            panic!("two languages")
        };
        assert_eq!(de.language.as_deref(), Some("de"));
        assert_eq!(it.language.as_deref(), Some("it"));
        assert_ne!(de.key, it.key);
    }

    #[test]
    fn multiple_servers_stop_at_four_distinct_gets_and_no_embed_follow_up() {
        let target = ImdbTarget::parse("tt1234:2:1").unwrap();
        let mut urls = Vec::new();
        let mut links = Links::default();
        collect(&target, 3, &mut links, |url| {
            urls.push(url.to_owned());
            match urls.len() {
                1 => Ok(json!({"servers":[
                    {"key":"bad&extra"}, {"key":"ignored", "headers":{}},
                    {"key":"first"}, {"key":"first"}, {"key":"second"},
                    {"key":"last","quality":"1080p"}, {"key":"not-used"}
                ]})),
                2 => Err(Failure::Removed),
                3 => Ok(json!({"link":"https://video.example.org/player/12"})),
                4 => Ok(json!({"link":"https://video.example.org/main.m3u8"})),
                _ => panic!("request budget"),
            }
        })
        .unwrap();
        assert_eq!(
            urls,
            [
                format!("{ORIGIN}/api/v1/s?imdb=tt1234&season=2&episode=1&type=tv"),
                format!("{ORIGIN}/api/v1/l?key=first"),
                format!("{ORIGIN}/api/v1/l?key=second"),
                format!("{ORIGIN}/api/v1/l?key=last"),
            ]
        );
        let tracks = links.segment(Edition::series(), "main").unwrap().tracks;
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].label, "1080p");
        assert!(tracks[0].adaptive && !tracks[0].download && !tracks[0].cast);
    }

    #[test]
    fn anonymous_fallback_stops_on_permission_and_verification() {
        let target = ImdbTarget::parse("tt1234").unwrap();
        for error in [
            Failure::Permission,
            Failure::Verification,
            Failure::RateLimited,
        ] {
            let mut calls = 0;
            let result = collect(&target, 3, &mut Links::default(), |_| {
                calls += 1;
                if calls == 1 {
                    Ok(json!({"servers":[{"key":"first"},{"key":"second"}]}))
                } else {
                    Err(error)
                }
            });
            assert_eq!(result, Err(error));
            assert_eq!(calls, 2);
        }
    }

    #[test]
    fn old_two_call_mode_cannot_fan_out_or_change_target() {
        let target = ImdbTarget::parse("tt1234").unwrap();
        let mut replies = [
            json!({"servers":[{"key":"a"},{"key":"b"}]}),
            json!({"link":"https://media.example.org/x.mp4","drm":true}),
        ]
        .into_iter();
        assert_eq!(
            collect(&target, 1, &mut Links::default(), |_| Ok(replies
                .next()
                .unwrap())),
            Err(Failure::Unavailable)
        );
        assert!(!same_target(&json!({"season":1}), &target));
        assert!(!same_target(&json!({"imdb":"tt123"}), &target));
    }
}
