// SPDX-License-Identifier: Apache-2.0
//! The two public HTML player branches of AnimeSamaProvider.emitSource.
//! Only a slot in a provider-published edition can propose a player.
//! The catalog never fetches these pages, even to probe availability.

use super::{Failure, Page, Request, Result, anchor, media, players, selected, web};
use omnira_source_sdk::{
    content::{MetadataValue, Track},
    host::http,
    protocol::HostHttpRequest,
    templates::{media::Edition, playback::load_links},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Site {
    Sendvid,
    Ansembed,
}

impl Site {
    fn origin(self) -> &'static str {
        match self {
            Self::Sendvid => "https://sendvid.com",
            Self::Ansembed => "https://ansembed.net",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Sendvid => "sendvid",
            Self::Ansembed => "ansembed",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Sendvid => "Sendvid",
            Self::Ansembed => "Ansembed",
        }
    }
}

/// No domain alias, player parameters, arbitrary URL, or title in the handle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Choice<'a> {
    site: Site,
    route: &'a str,
    id: &'a str,
}

impl<'a> Choice<'a> {
    fn new(site: Site, route: &'a str, id: &'a str) -> Option<Self> {
        let allowed = match site {
            Site::Sendvid => matches!(route, "page" | "v" | "embed"),
            Site::Ansembed => matches!(route, "page" | "e" | "embed"),
        };
        if !allowed
            || !(3..=48).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            || matches!(
                id.to_ascii_lowercase().as_str(),
                "login"
                    | "logout"
                    | "account"
                    | "register"
                    | "admin"
                    | "auth"
                    | "session"
                    | "api"
                    | "password"
                    | "upload"
                    | "embed"
                    | "oauth"
                    | "signin"
                    | "signup"
            )
        {
            return None;
        }
        Some(Self { site, route, id })
    }

    fn published(raw: &'a str) -> Option<Self> {
        let site = [Site::Sendvid, Site::Ansembed].into_iter().find(|s| {
            raw.strip_prefix(s.origin())
                .is_some_and(|tail| tail.starts_with('/'))
        })?;
        let raw = raw.strip_prefix(site.origin())?.strip_prefix('/')?;
        let path = raw.strip_suffix('/').unwrap_or(raw);
        let (route, id) = match path.split_once('/') {
            None => ("page", path),
            Some(("page", _)) => return None,
            Some(pair) => pair,
        };
        Self::new(site, route, id)
    }

    fn url(self) -> String {
        let origin = self.site.origin();
        if self.route == "page" {
            format!("{origin}/{}", self.id)
        } else {
            format!("{origin}/{}/{}", self.route, self.id)
        }
    }

    fn handle(self, rank: u8, part: &str) -> String {
        format!(
            "builtin.{}.anime.{rank}.{}.{}.{part}",
            self.site.key(),
            self.route,
            self.id
        )
    }

    fn parse(handle: &'a str, provider: &str) -> Option<(Self, u8, String)> {
        let site = [Site::Sendvid, Site::Ansembed]
            .into_iter()
            .find(|s| s.key() == provider)?;
        let mut fields = handle
            .strip_prefix(&format!("builtin.{provider}.anime."))?
            .splitn(4, '.');
        let rank = fields
            .next()?
            .parse::<u8>()
            .ok()
            .filter(|n| (1..=16).contains(n))?;
        let choice = Self::new(site, fields.next()?, fields.next()?)?;
        let part = fields.next()?;
        if choice.handle(rank, part) != handle {
            return None;
        }
        let (path, _, _) = selected(&part.strip_prefix("p.")?.replace('.', "/"))?;
        let language = anchor(&path)?.1?;
        Some((choice, rank, language.to_owned()))
    }
}

pub(super) fn published(raw: &str) -> bool {
    Choice::published(raw).is_some()
}

pub(super) fn attach(page: &mut Page, table: &players::Table) -> Result<()> {
    let mut has_direct = false;
    for part in &mut page.work.parts {
        let encoded = part
            .key
            .strip_prefix("p.")
            .ok_or(Failure::InvalidResponse)?;
        let (path, slot, _) =
            selected(&encoded.replace('.', "/")).ok_or(Failure::InvalidResponse)?;
        let language = anchor(&path)
            .and_then(|a| a.1)
            .ok_or(Failure::InvalidResponse)?;
        let tracks = &mut part
            .segments
            .first_mut()
            .ok_or(Failure::InvalidResponse)?
            .tracks;
        let mut direct = false;
        let mut seen = BTreeSet::new();
        for (rank, url) in table.slots(slot) {
            let Some(choice) = Choice::published(url) else {
                direct = true;
                continue;
            };
            let site = choice.site;
            if !seen.insert((site.key(), choice.id)) {
                continue;
            }
            let handle = choice.handle(rank, &part.key);
            // Long work keys never get truncated or rebound to a shorter ID.
            if "links.v1.".len() + handle.len() > 246 {
                continue;
            }
            let label = format!(
                "{} · Lecteur {rank} · {}",
                site.label(),
                language.to_ascii_uppercase()
            );
            let mut track = Track::playback_server(
                &format!("{}-{rank}", site.key()),
                "video",
                &label,
                &handle,
            )?;
            track.seekable = true;
            tracks.push(track);
            page.work
                .metadata
                .entry(format!("omnira.playback.provider.{}", site.key()))
                .or_insert_with(|| MetadataValue {
                    version: 1,
                    values: BTreeMap::from([("origin".into(), site.origin().to_owned())]),
                });
        }
        if direct {
            has_direct = true;
        } else {
            tracks.retain(|track| track.key != "animesama");
        }
        if tracks.is_empty() {
            return Err(Failure::Unavailable);
        }
    }
    if !has_direct {
        page.work
            .metadata
            .remove("omnira.playback.provider.animesama");
    }
    Ok(())
}

fn fetch(url: &str) -> Result<String> {
    let mut request = HostHttpRequest::get(url);
    request.use_cookies = false;
    request.allow_redirects = false;
    let reply = http::request(&request).map_err(|s| match s.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        "source.rate_limited" => Failure::RateLimited,
        "source.region" => Failure::Region,
        "source.removed" => Failure::Removed,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    })?;
    if reply.final_url != url {
        return Err(Failure::Permission);
    }
    if reply
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || reply.body.contains("<title>Just a moment...</title>")
        || reply.body.contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    match reply.status {
        200 if reply.body.is_empty() || reply.body.len() > 1024 * 1024 => {
            Err(Failure::InvalidResponse)
        }
        200 => Ok(reply.body),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        300..=399 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

// A published player is an offer to inspect one public page. Never emulate
// private, interactive, header-dependent or ad-supported player sessions.
fn public_player(html: &str) -> Result<()> {
    let blocked = "input[type=password], [data-drm], [data-encrypted], [data-license], \
        [data-headers], [data-token], [data-private], [data-age-gate], [data-ad-tag], \
        video.trailer, video.ad, video[hidden], [data-preview], [data-premium]";
    if !web::rows(html, blocked, &[("", "id")], 1)?.is_empty() {
        return Err(Failure::Permission);
    }
    let lower = html.to_ascii_lowercase();
    if [
        "captcha",
        "widevine",
        "clearkey",
        "licenseurl",
        "requestheaders",
        "adtagurl",
        "keysystems",
        "this video is private",
        "sign in to watch",
        "age verification",
        "video is unavailable",
        "video has been removed",
        "age-restricted",
    ]
    .iter()
    .any(|flag| lower.contains(flag))
    {
        return Err(Failure::Permission);
    }
    Ok(())
}

fn clear(page: &str, value: &str) -> Option<String> {
    let url = web::direct_url(page, value)?;
    if url.contains(['?', '#', '%', '@', '\\', '|'])
        || url.matches("://").count() != 1
        || url.strip_prefix("https://")?.split('/').any(|part| {
            matches!(
                part.to_ascii_lowercase().as_str(),
                "" | "."
                    | ".."
                    | "embed"
                    | "trailer"
                    | "preview"
                    | "drm"
                    | "ads"
                    | "proxy"
                    | "private"
                    | "samples"
            )
        })
    {
        return None;
    }
    Some(url)
}

// Read only a quoted literal attached to the published player property.
// Expressions, computed references and protected player data are unsupported.
fn literals<'a>(html: &'a str, name: &'a str) -> impl Iterator<Item = String> + 'a {
    players::code(html)
        .flat_map(players::statements)
        .flat_map(move |statement| {
            statement
                .match_indices(name)
                .filter_map(move |(offset, _)| {
                    let before = statement[..offset].trim_end();
                    let after = &statement[offset + name.len()..];
                    let (before, after) = match before.chars().next_back() {
                        Some(q @ ('\'' | '"')) => {
                            (before.strip_suffix(q)?.trim_end(), after.strip_prefix(q)?)
                        }
                        _ => (before, after),
                    };
                    if !matches!(before, "" | "var" | "let" | "const")
                        && !before.ends_with(['{', ','])
                    {
                        return None;
                    }
                    let raw = after.trim_start().strip_prefix(['=', ':'])?.trim_start();
                    let quote = raw.chars().next().filter(|v| matches!(v, '\'' | '"'))?;
                    let (url, rest) = raw.strip_prefix(quote)?.split_once(quote)?;
                    if url.len() > 2048
                        || !(rest.trim().is_empty() || rest.trim_start().starts_with([',', '}']))
                    {
                        return None;
                    }
                    Some(url.replace("\\/", "/"))
                })
        })
        .take(16)
}

fn media_tracks(page: &str, html: &str, site: Site, rank: u8, lang: &str) -> Result<Vec<Track>> {
    public_player(html)?;
    let players = web::rows(html, "video", &[("", "id")], 2)?;
    if players.len() > 1 {
        return Err(Failure::Unavailable);
    }
    let mut tracks = vec![];
    let mut seen = BTreeSet::new();
    let voice = matches!(lang, "vf" | "vf1" | "vf2").then_some("fr");
    let label = format!("{} {rank}", site.label());
    let mut offer = |raw: &str, mime: Option<&str>, quality: Option<u32>| {
        let Some(url) = clear(page, raw) else { return };
        let quality = quality.or_else(|| url.rsplit('/').next().and_then(media::quality));
        if let Some(mut track) = media::video(&url, mime, &label, quality, None, voice, lang)
            && matches!(track.format.as_deref(), Some("mp4" | "hls"))
            && seen.insert(url)
        {
            track
                .label
                .push_str(&format!(" · {}", lang.to_ascii_uppercase()));
            tracks.push(track);
        }
    };
    if !players.is_empty() {
        for row in web::rows(
            html,
            "video, video source",
            &[
                ("", "src"),
                ("", "data-src"),
                ("", "type"),
                ("", "label"),
                ("", "size"),
                ("", "data-quality"),
            ],
            32,
        )? {
            if let Some(raw) = web::field(&row, 0).or_else(|| web::field(&row, 1)) {
                let quality = (3..=5).filter_map(|i| web::field(&row, i)).find_map(|s| {
                    media::quality(s)
                        .or_else(|| s.parse::<u32>().ok().filter(|v| (1..=65536).contains(v)))
                });
                offer(raw, web::field(&row, 2), quality);
            }
        }
    } else {
        let field = if site == Site::Ansembed {
            "file"
        } else {
            "video_source"
        };
        for raw in literals(html, field) {
            if site != Site::Ansembed || raw.to_ascii_lowercase().ends_with(".m3u8") {
                offer(&raw, None, None);
            }
        }
        for row in web::rows(
            html,
            "meta[property='og:video:secure_url'], meta[property='og:video'], \
             meta[name='twitter:player:stream'], meta[itemprop=contentUrl]",
            &[("", "content")],
            8,
        )? {
            if let Some(raw) = web::field(&row, 0) {
                offer(raw, None, None);
            }
        }
    }
    if !players.is_empty() && !tracks.is_empty() {
        for row in web::rows(
            html,
            "video track[kind=subtitles], video track[kind=captions]",
            &[("", "src"), ("", "srclang"), ("", "type"), ("", "label")],
            16,
        )? {
            if let Some(url) = web::field(&row, 0).and_then(|raw| clear(page, raw))
                && let Some(code) = web::field(&row, 1)
                && let Some(mut track) = media::caption(&url, code, web::field(&row, 2))
                && seen.insert(url)
            {
                if let Some(title) = web::field(&row, 3).and_then(media::label) {
                    track.label = title.into();
                }
                tracks.push(track);
            }
        }
    }
    Ok(tracks)
}

fn resolve(choice: Choice<'_>, rank: u8, lang: &str) -> Result<Vec<Track>> {
    let page = choice.url();
    let html = fetch(&page)?;
    let tracks = media_tracks(&page, &html, choice.site, rank, lang)?;
    if !tracks.is_empty() {
        return Ok(tracks);
    }
    if choice.site == Site::Sendvid && choice.route != "embed" {
        // The alternative must be published by this exact public page.
        // A denial, rate limit, redirect or challenge never enters this path.
        let alternate = Choice {
            route: "embed",
            ..choice
        }
        .url();
        for row in web::rows(
            &html,
            "iframe[src], link[rel=alternate], meta[property='og:video']",
            &[("", "src"), ("", "href"), ("", "content")],
            16,
        )? {
            if row
                .iter()
                .flatten()
                .any(|v| web::direct_url(&page, v).as_ref() == Some(&alternate))
            {
                return media_tracks(&alternate, &fetch(&alternate)?, choice.site, rank, lang);
            }
        }
    }
    Err(Failure::Unavailable)
}

pub(super) fn links(request: &Request, handle: &str, key: &str) -> Result<Page> {
    let (choice, rank, lang) = Choice::parse(handle, key).ok_or(Failure::Permission)?;
    load_links(
        request,
        Edition::anime(),
        choice.site.label(),
        |_, cursor, links| {
            if cursor.is_some() {
                return Err(Failure::Stale);
            }
            for track in resolve(choice, rank, &lang)? {
                links.add(track)?;
            }
            Ok(None)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_identity_has_one_service_one_rank_and_one_edition() {
        let item = Choice::published("https://sendvid.com/v/aBc_3").unwrap();
        let key = item.handle(3, "p.catalogue.river.saison1.vf1.slot.0.12");
        assert_eq!(
            Choice::parse(&key, "sendvid"),
            Some((item, 3, "vf1".into()))
        );
        assert_eq!(Choice::parse(&key, "ansembed"), None);
        assert_eq!(Choice::parse(&key.replace(".3.", ".03."), "sendvid"), None);
        for raw in [
            "https://sendvid.com.evil.test/abc",
            "https://sendvid.com/%2e%2e/id",
            "https://sendvid.com/login",
            "https://ansembed.net/e/id#x",
            "https://sendvid.com/v/abc?q=x",
            "https://else.test/embed/abc",
            "http://sendvid.com/v/abc",
        ] {
            assert!(!published(raw));
        }
    }

    #[test]
    fn only_static_properties_supply_media() {
        let html = r#"<script>const item={file:'https://cdn.example.org/show.m3u8'};
            const other={file:'https://cdn.example.org/other.m3u8'+getValue()};</script>"#;
        assert_eq!(
            literals(html, "file").collect::<Vec<_>>(),
            vec!["https://cdn.example.org/show.m3u8"]
        );
    }
}
