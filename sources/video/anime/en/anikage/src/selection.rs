// SPDX-License-Identifier: Apache-2.0
//! AniKage's per-episode server list and reader-selected sources.
//! Shared by the standalone catalog and the two Raghav registrations.
use omnira_regional_video::{
    media, players,
    raghav::{self, Result, positive},
    routing,
    web::steps,
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::HostHttpRequest,
    templates::media::Edition,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const ORIGIN: &str = "https://anikage.cc";

pub fn read(path: &str) -> Result<Value> {
    raghav::json(HostHttpRequest::get(format!(
        "{ORIGIN}/api/media/anime/{path}"
    )))
}
pub fn field(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| {
        !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control) && !s.contains("://")
    })
}
pub fn component(raw: &str, max: usize) -> bool {
    (1..=max).contains(&raw.len())
        && raw
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
pub fn public(row: &Value) -> bool {
    row.is_object()
        && [
            "isAdult",
            "adult",
            "nsfw",
            "drm",
            "isDrm",
            "isEncrypted",
            "requiresAuth",
            "requiresLogin",
            "premium",
            "isPremium",
            "locked",
            "protected",
            "private",
            "isPrivate",
            "isLocked",
            "subscriptionRequired",
            "authenticationRequired",
            "isPreview",
            "isTrailer",
            "notWebReady",
        ]
        .iter()
        .all(|k| row[*k].is_null() || row[*k] == false)
        && [
            "behaviorHints",
            "headers",
            "proxyHeaders",
            "requestHeaders",
            "license",
            "licenseUrl",
            "widevine",
            "cookies",
            "cookie",
            "referer",
            "referrer",
            "authorization",
            "expiresAt",
            "expires_at",
        ]
        .iter()
        .all(|k| row[*k].is_null())
        && !row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(field)
            .any(|g| g.eq_ignore_ascii_case("hentai"))
}

/// A response need not echo the request. If it does, every explicit coordinate must agree.
pub fn matches_episode(row: &Value, slug: &str, number: u32) -> bool {
    ["slug", "animeSlug"]
        .iter()
        .all(|key| row[*key].is_null() || row[*key] == slug)
        && ["episode", "episodeNumber"].iter().all(|key| {
            let n = &row[*key];
            n.is_null()
                || n.as_u64() == Some(u64::from(number))
                || n.as_str().and_then(positive) == Some(number)
        })
}

pub fn matches_audio(row: &Value, audio: &str) -> bool {
    (row["isDub"].is_null() || row["isDub"] == (audio == "dub"))
        && ["language", "lang", "audio", "subType"].iter().all(|key| {
            match row[*key]
                .as_str()
                .map(str::trim)
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("sub" | "subbed") => audio == "sub",
                Some("dub" | "dubbed") => audio == "dub",
                _ => true,
            }
        })
}

pub fn servers(slug: &str, number: u32) -> Result<BTreeMap<(String, String), String>> {
    let doc = read(&format!("{slug}/episodes/{number}/servers"))?;
    if !public(&doc) {
        return Err(Failure::Unavailable);
    }
    if !matches_episode(&doc, slug, number) || !fresh(&doc) {
        return Err(Failure::Stale);
    }
    let mut ambiguous = BTreeSet::new();
    let mut out = BTreeMap::new();
    for row in doc["servers"].as_array().ok_or(Failure::InvalidResponse)? {
        if !public(row) || !matches_episode(row, slug, number) || !fresh(row) {
            continue;
        }
        let Some(id) = row["id"].as_str().filter(|s| component(s, 32)) else {
            continue;
        };
        let provider = match row["providerId"].as_str() {
            None if row["providerId"].is_null() => id,
            Some("") => id,
            Some(p) if component(p, 32) => p,
            _ => continue,
        };
        for audio in ["sub", "dub"] {
            let types = &row["subTypes"];
            if !types.is_null()
                && !types
                    .as_array()
                    .is_some_and(|a| a.is_empty() || a.iter().any(|t| t == audio))
            {
                continue;
            }
            // A server may conflict for one audio mode while an independent
            // server or the other audio mode still has one exact mapping.
            let key = (id.to_owned(), audio.to_owned());
            if let Some(prev) = out.insert(key.clone(), provider.to_owned())
                && prev != provider
            {
                ambiguous.insert(key);
            }
        }
    }
    out.retain(|key, _| !ambiguous.contains(key));
    Ok(out)
}

fn language(label: &str) -> Option<&str> {
    match label.to_lowercase().as_str() {
        "english" | "english cc" | "english sdh" | "english forced" => Some("en"),
        "spanish" => Some("es"),
        "japanese" => Some("ja"),
        "indonesian" => Some("id"),
        "french" => Some("fr"),
        "hindi" => Some("hi"),
        "deutsch" | "german" => Some("de"),
        "italian" | "italiano" => Some("it"),
        "arabic" | "العربية" => Some("ar"),
        "portuguese" => Some("pt"),
        "sub" | "dub" => None,
        "español" => Some("es"),
        "français" => Some("fr"),
        "한국어" | "korean" => Some("ko"),
        "日本語" => Some("ja"),
        "português" => Some("pt"),
        _ => media::language(label).filter(|v| {
            v.split(['-', '_']).next().is_some_and(|s| {
                (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic())
            })
        }),
    }
}

pub fn fresh(row: &Value) -> bool {
    row["stale"].is_null() || row["stale"] == false
}
pub fn height(row: &Value) -> Option<u32> {
    ["quality", "label"].iter().find_map(|key| {
        let raw = field(&row[*key])?;
        media::quality(raw).or_else(|| {
            raw.split_whitespace().find_map(|part| {
                let n = positive(part)?;
                media::quality(&format!("{n}p"))
            })
        })
    })
}

pub fn spoken(row: &Value) -> Option<&str> {
    ["audio", "language"]
        .into_iter()
        .filter_map(|k| field(&row[k]))
        .filter(|s| !matches!(s.to_ascii_lowercase().as_str(), "sub" | "dub"))
        .find_map(language)
}

pub fn sidecar(row: &Value, file: &str) -> Option<Track> {
    if !public(row) || !fresh(row) {
        return None;
    }
    let tag = ["lang", "label", "language"]
        .iter()
        .filter_map(|k| field(&row[*k]))
        .find_map(language)?;
    let mut t = media::caption(row[file].as_str()?, tag, None)?;
    if let Some(label) = field(&row["label"]).and_then(media::label)
        && let Some((_, suffix)) = label.rsplit_once(' ')
        && matches!(
            suffix.to_ascii_lowercase().as_str(),
            "cc" | "sdh" | "forced"
        )
    {
        t.key.push_str(&format!(":{}", suffix.to_ascii_lowercase()));
        t.label = label.to_owned();
    }
    Some(t)
}

pub struct Choice<'a> {
    pub slug: &'a str,
    pub number: u32,
    pub audio: &'a str,
    pub server: &'a str,
    pub provider: &'a str,
}

#[derive(Default)]
pub struct Renditions {
    pub(super) videos: Vec<Track>,
    pub(super) captions: Vec<Track>,
}

impl Renditions {
    fn contains(&self, t: &Track) -> bool {
        self.videos.iter().any(|v| {
            v.key == t.key || (v.url.is_some() && v.url == t.url && v.language == t.language)
        })
    }
    pub fn push(&mut self, t: Track) {
        if self.videos.len() < 64 && !self.contains(&t) {
            self.videos.push(t);
        }
    }
    pub fn caption(&mut self, t: Track) {
        if self.captions.len() < 32
            && !self
                .captions
                .iter()
                .any(|cc| cc.key == t.key || cc.url == t.url)
        {
            self.captions.push(t);
        }
    }
    pub fn is_empty(&self) -> bool {
        self.videos.is_empty()
    }
    pub fn merge(&mut self, other: Self) {
        if other.is_empty() {
            return;
        }
        if self.is_empty() {
            *self = other;
            return;
        }
        // A selection shares its caption menu. Intersect only if another cut is added.
        let before = self.videos.len();
        for t in other.videos {
            self.push(t)
        }
        if before != self.videos.len() {
            self.captions.retain(|cc| {
                other
                    .captions
                    .iter()
                    .any(|t| t.key == cc.key && t.url == cc.url)
            })
        }
    }
    pub fn selected(mut self, req: &Request, name: &str) -> Result<Page> {
        if self.is_empty() {
            return Err(Failure::Unavailable);
        }
        self.videos
            .extend(self.captions.into_iter().take(64 - self.videos.len()));
        routing::selected(req, Edition::anime(), name, self.videos)
    }
}

impl Choice<'_> {
    pub fn load(&self, limit: usize) -> Result<Renditions> {
        let (mut rows, mirrors) = self.fetch(self.server, &Renditions::default())?;
        for mirror in mirrors.iter().take(limit.min(2)) {
            match self.fetch(mirror, &rows) {
                Ok((other, _)) => rows.merge(other),
                Err(e) if steps::missing(&e) || e == Failure::Stale => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(rows)
    }
    fn fetch(&self, server: &str, previous: &Renditions) -> Result<(Renditions, Vec<String>)> {
        let Self {
            slug,
            number,
            audio,
            provider,
            ..
        } = self;
        let body = read(&format!(
            "{slug}/episodes/{number}/sources?provider={provider}&lang={audio}&server={server}"
        ))?;
        if !public(&body) {
            return Err(Failure::Unavailable);
        }
        if !fresh(&body)
            || !matches_episode(&body, slug, *number)
            || !matches_audio(&body, audio)
            || (!body["serverId"].is_null() && body["serverId"] != server)
            || (!body["server"].is_null() && body["server"] != server)
            || (!body["providerId"].is_null() && body["providerId"] != *provider)
        {
            return Err(Failure::Stale);
        }
        let mut seen = BTreeSet::from([server]);
        let mirrors = body["mirrors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| component(s, 32) && seen.insert(*s))
            .take(2)
            .map(str::to_owned)
            .collect();
        Ok((self.tracks(&body, server, previous), mirrors))
    }
    fn matches_file(&self, row: &Value, url: &str) -> bool {
        use omnira_regional_video::episode;
        let label = row["label"].as_str().unwrap_or_default();
        label.len() <= 256
            && (row["providerId"].is_null() || row["providerId"] == self.provider)
            && episode::agrees((None, Some(self.number)), &[label, episode::filename(url)])
    }
    pub fn tracks(&self, body: &Value, server: &str, previous: &Renditions) -> Renditions {
        let mode = if self.audio == "dub" { "Dub" } else { "Sub" };
        let quality = |row: &Value| {
            height(row).or_else(|| {
                (server != self.server)
                    .then(|| media::quality(server))
                    .flatten()
            })
        };
        let mut result = Renditions::default();
        let eligible = |row: &&Value| {
            public(row)
                && fresh(row)
                && matches_episode(row, self.slug, self.number)
                && matches_audio(row, self.audio)
        };
        for row in body["sources"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(eligible)
        {
            let Some(url) = row["url"].as_str() else {
                continue;
            };
            if !self.matches_file(row, url) {
                continue;
            }
            let declared = match row["type"].as_str() {
                Some("video" | "") | None if row["isM3U8"] == true => Some("hls"),
                Some("video" | "") | None => None,
                Some(kind) => Some(kind),
            };
            let label = field(&row["server"])
                .and_then(media::label)
                .unwrap_or(server);
            if let Some(mut t) =
                media::video(url, declared, label, quality(row), None, spoken(row), "")
            {
                // Discard a repeated URL before it claims the new mirror key.
                if previous.contains(&t)
                    || (!row["isM3U8"].is_null()
                        && row["isM3U8"] != (t.format.as_deref() == Some("hls")))
                {
                    continue;
                }
                t.edition = Some(mode.into());
                t.seekable = true;
                result.push(t);
            }
        }
        for (key, field) in [
            ("embeds", "url"),
            ("embedOptions", "url"),
            ("sources", "embedUrl"),
        ] {
            for row in body[key].as_array().into_iter().flatten().filter(eligible) {
                if let Some(url) = row[field].as_str()
                    && self.matches_file(row, url)
                    && let Some(player) = players::registered(url)
                    && let Ok(mut t) = player.proposed(url)
                {
                    if let Some(q) = quality(row) {
                        media::describe_choice(&mut t, &format!("{q}p"), "Multi Audio");
                    }
                    t.language = spoken(row).map(str::to_owned);
                    t.edition = Some(mode.into());
                    result.push(t)
                }
            }
        }
        for sub in body["subtitles"].as_array().into_iter().flatten() {
            if matches_episode(sub, self.slug, self.number)
                && sub["file"]
                    .as_str()
                    .is_some_and(|url| self.matches_file(sub, url))
                && let Some(track) = sidecar(sub, "file")
            {
                result.caption(track)
            }
        }
        result
    }
}
