// SPDX-License-Identifier: Apache-2.0
//! Anonymous, same-site catalogs with an explicitly selected HTML5 video.
//! A catalog never downloads a player, a playlist, a frame or a subtitle.
use crate::{Site, get, media, provider, text};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    host::utilities,
    protocol::{BookDetails, BookItem, BookPage},
    templates::{
        media::Edition,
        playback::{Links, load_links},
    },
};
use std::{collections::BTreeSet, marker::PhantomData};

pub mod steps;

pub type Result<T> = std::result::Result<T, Failure>;
pub type Row = Vec<Option<String>>;
pub type Field = (&'static str, &'static str);

pub fn rows(body: &str, pattern: &str, fields: &[Field], limit: u32) -> Result<Vec<Row>> {
    utilities::html_rows(body, pattern, fields, limit).map_err(|_| Failure::InvalidResponse)
}

pub fn field(row: &Row, i: usize) -> Option<&str> {
    row.get(i)?
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

/// Decode a single UTF-8 form value. Callers still validate the resulting field.
pub fn form_value(raw: &str) -> Option<String> {
    let mut bytes = raw.bytes();
    let mut out = Vec::with_capacity(raw.len());
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'%' => {
                let hi = char::from(bytes.next()?).to_digit(16)?;
                let lo = char::from(bytes.next()?).to_digit(16)?;
                (hi * 16 + lo) as u8
            }
            b'+' => b' ',
            other => other,
        });
    }
    String::from_utf8(out).ok()
}

pub fn query(url: &str, field: &str, value: &str) -> Result<String> {
    utilities::query(url, field, value).map_err(|_| Failure::InvalidResponse)
}

pub fn empty() -> BookPage {
    BookPage {
        books: vec![],
        has_next_page: false,
    }
}

pub fn fetch<T: Web>(url: &str) -> Result<String> {
    url.strip_prefix(T::BASE)
        .and_then(|u| u.strip_prefix('/'))
        .filter(|v| {
            !v.starts_with('/') && !v.contains(['#', '\\']) && !v.chars().any(char::is_control)
        })
        .ok_or(Failure::Permission)?;
    get(url)
}

// Keep only canonical public routes. An opaque choice has no query, URL,
// authority, credentials, fragment, extension supplied by the resolver or
// free-form string that could be reinterpreted as an outbound request.
fn split(path: &str) -> Option<(&'static str, &str)> {
    if path.len() > 190 {
        return None;
    }
    let (suffix, base) = if let Some(s) = path.strip_suffix(".html") {
        ("h", s)
    } else if let Some(s) = path.strip_suffix(".json") {
        ("j", s)
    } else if let Some(s) = path.strip_suffix('/') {
        ("d", s)
    } else {
        ("p", path)
    };
    if !base.split('/').all(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            && !matches!(
                s.to_ascii_lowercase().as_str(),
                "login"
                    | "logout"
                    | "admin"
                    | "account"
                    | "auth"
                    | "register"
                    | "session"
                    | "oauth"
                    | "wp-admin"
                    | "wp-login"
                    | "password"
            )
    }) {
        return None;
    }
    Some((suffix, base))
}

pub fn route(raw: &str) -> Result<&str> {
    split(raw).map(|_| raw).ok_or(Failure::InvalidResponse)
}

pub fn path<T: Web>(href: &str) -> Option<&str> {
    let href = href.trim();
    let local = if let Some(full) = href.strip_prefix(T::BASE) {
        full.strip_prefix('/')?
    } else if href.starts_with("//") {
        href.strip_prefix(T::BASE.strip_prefix("https:")?)?
            .strip_prefix('/')?
    } else {
        href.strip_prefix('/')
            .or_else(|| href.strip_prefix("./"))
            .unwrap_or(href)
    };
    T::catalog_path(local).ok()
}

fn encode(raw: &str) -> Result<String> {
    let (suffix, base) = split(raw).ok_or(Failure::InvalidResponse)?;
    Ok(format!("{suffix}.{}", base.replace('/', ".")))
}

fn decode(value: &str) -> Result<String> {
    let (suffix, base) = value.split_once('.').ok_or(Failure::Permission)?;
    if base.contains('/') {
        return Err(Failure::Permission);
    }
    let suffix = match suffix {
        "d" => "/",
        "h" => ".html",
        "j" => ".json",
        "p" => "",
        _ => return Err(Failure::Permission),
    };
    let path = format!("{}{suffix}", base.replace('.', "/"));
    if encode(&path).as_deref() != Ok(value) {
        return Err(Failure::Permission);
    }
    Ok(path)
}

fn cover<T: Web>(src: &str) -> Option<String> {
    let src = text(src, 2048)?;
    if src.contains(['#', '?', '\\']) || src.chars().any(char::is_whitespace) {
        return None;
    }
    let path = src
        .strip_prefix(T::BASE)
        .and_then(|p| p.strip_prefix('/'))
        .or_else(|| src.strip_prefix('/').filter(|v| !v.starts_with('/')))?;
    (!path.is_empty() && !path.contains("..") && !path.contains(':'))
        .then(|| format!("{}/{path}", T::BASE))
}

pub fn item<T: Web>(href: &str, title: &str, image: Option<&str>) -> Option<BookItem> {
    let path = path::<T>(href)?;
    T::kind(path).ok()?;
    Some(BookItem {
        key: format!("{}/{path}", T::BASE),
        title: text(title, 512)?.to_string(),
        author: None,
        cover_url: image.and_then(cover::<T>),
    })
}

pub fn catalog<T: Web>(
    html: &str,
    selector: &str,
    fields: &[Field],
    more: bool,
) -> Result<BookPage> {
    let mut keys = BTreeSet::new();
    let mut page = empty();
    for row in rows(html, selector, fields, 512)? {
        let (Some(url), Some(title)) = (
            field(&row, 0),
            field(&row, 1)
                .or_else(|| field(&row, 3))
                .or_else(|| field(&row, 5)),
        ) else {
            continue;
        };
        if let Some(book) = item::<T>(url, title, field(&row, 2).or_else(|| field(&row, 4)))
            && keys.insert(book.key.clone())
        {
            page.books.push(book);
        }
    }
    page.has_next_page = more && !page.books.is_empty();
    Ok(page)
}

pub fn info<T: Web>(
    path: &str,
    body: &str,
    fields: &[Field],
    genres: Option<&str>,
) -> Result<BookDetails> {
    let values = rows(body, "html", fields, 1)?;
    let fields = values.first().ok_or(Failure::InvalidResponse)?;
    let title = field(fields, 0)
        .or_else(|| field(fields, 3))
        .and_then(|v| text(v, 512))
        .ok_or(Failure::InvalidResponse)?;
    let mut tags = vec![];
    if let Some(selector) = genres {
        for value in rows(body, selector, &[("", "")], 128)? {
            if let Some(tag) = field(&value, 0).and_then(|t| text(t, 96))
                && !tags.iter().any(|s| s == tag)
            {
                tags.push(tag.to_string());
            }
        }
    }
    Ok(BookDetails {
        key: format!("{}/{path}", T::BASE),
        title: title.into(),
        author: None,
        description: field(fields, 1)
            .and_then(|v| text(v, 8192))
            .map(str::to_owned),
        cover_url: field(fields, 2)
            .or_else(|| field(fields, 4))
            .and_then(cover::<T>),
        status: None,
        genres: tags,
    })
}

pub struct Episode {
    pub target: String,
    pub title: String,
    pub number: Option<u32>,
    pub season: Option<(u32, String)>,
}

pub fn episode<T: Web>(url: &str, title: &str, number: Option<u32>) -> Option<Episode> {
    let target = path::<T>(url)?;
    if !T::playable(target) {
        return None;
    }
    let title = text(title, 512)
        .map(str::to_owned)
        .or_else(|| number.map(|n| n.to_string()))?;
    Some(Episode {
        target: target.into(),
        title,
        number: number.filter(|n| *n <= 999999),
        season: None,
    })
}

pub fn film<T: Web>(path: &str, title: &str) -> Result<Vec<Episode>> {
    let entry = episode::<T>(path, title, None).ok_or(Failure::Unavailable)?;
    Ok(vec![entry])
}

pub struct Hosted<T>(PhantomData<T>);

pub trait Web: Sized {
    const ID: &'static str;
    const KEY: &'static str;
    const NAME: &'static str;
    const LANG: &'static str;
    const BASE: &'static str;
    const INFO: &'static str;
    const LISTS: &'static [(&'static str, &'static str)];
    const NSFW: bool = false;
    const PLAYER: &'static str = "video";
    const EXTRACTOR_ROUTING: bool = false;
    const EXTRACTOR_CHOICES: bool = false;
    /// Only new selections on a negotiated host use this handler.
    const STEPS: Option<steps::Handler> = None;

    /// Opt in per selection. A server with no extra steps keeps its legacy budget.
    fn needs_steps(_target: &str) -> bool {
        true
    }

    /// Further restrict public GET paths to the selected provider and asset.
    fn step_path(target: &str, path: &str) -> bool {
        target == path && route(path).is_ok()
    }
    // A reviewed metadata route may use a localized slug. The selected
    // provider still has the stricter canonical handle and route checks.
    fn catalog_path(raw: &str) -> Result<&str> {
        route(raw)
    }
    fn list(section: &str, page: u32) -> Result<BookPage>;
    fn search(query: &str, page: u32) -> Result<BookPage>;
    fn details(path: &str, body: &str) -> Result<BookDetails>;
    fn kind(path: &str) -> Result<&'static str>;
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>>;
    fn episode_page(req: &Request, html: &str) -> Result<Page> {
        index::<Self>(req, Self::episodes(&req.work_key, html)?)
    }
    fn playable(path: &str) -> bool;
    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        html5(page, body, Self::NAME, Self::PLAYER, links)
    }
    fn load(target: &str, links: &mut Links) -> Result<()> {
        let page = format!("{}/{target}", Self::BASE);
        let body = fetch::<Self>(&page)?;
        Self::resolve(&page, &body, links)
    }

    /// Only after the selected provider and canonical target have been checked.
    /// A provider that proposes a single installed resolver must also opt in
    /// to EXTRACTOR_ROUTING and call routing::handoff for that response.
    /// For multiple services or mixed direct tracks, opt in to EXTRACTOR_CHOICES
    /// and use routing::selected on the rows for this episode only.
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        load_links(req, edition, Self::NAME, |_, _, links| {
            Self::load(target, links)?;
            Ok(None)
        })
    }
}

fn edition(kind: &str) -> Result<Edition<'static>> {
    match kind {
        "movie" => Ok(Edition::movie()),
        "series" => Ok(Edition::series()),
        "anime" => Ok(Edition::anime()),
        _ => Err(Failure::Unsupported),
    }
}

pub(crate) fn index<T: Web>(req: &Request, entries: Vec<Episode>) -> Result<Page> {
    let key = &req.work_key;
    let kind = T::kind(T::catalog_path(key)?)?;
    let edition = edition(kind)?;
    if entries.len() > 512 || kind == "movie" && entries.len() > 1 {
        return Err(Failure::InvalidResponse);
    }
    let mut page: Page = edition.work(key, T::NAME, vec![]).into();
    provider(&mut page.work, T::KEY, T::BASE);
    let mut seen = BTreeSet::new();
    let mut after = req.cursor.as_deref();
    for episode in entries {
        if !T::playable(&episode.target) {
            return Err(Failure::Permission);
        }
        let id = encode(&episode.target)?;
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(cursor) = after {
            if cursor == id {
                after = None;
            }
            continue;
        }
        if page.work.parts.len() == 128 {
            page.next_cursor = page.work.parts.last().map(|p| p.key.clone());
            break;
        }
        let marker = if T::STEPS.is_some()
            && T::needs_steps(&episode.target)
            && steps::FEATURE.supported()
        {
            "steps."
        } else {
            ""
        };
        let mut server = Track::playback_server(
            T::KEY,
            "video",
            T::NAME,
            &format!("builtin.{}.{marker}{kind}.{id}", T::KEY),
        )?;
        server.seekable = true;
        let segments = vec![edition.segment("main", vec![server])];
        let number = episode.number.map(|n| n.to_string());
        let part = if let Some((n, title)) = episode.season {
            if kind == "movie" || !(1..=999_999).contains(&n) {
                return Err(Failure::InvalidResponse);
            }
            let collection =
                omnira_source_sdk::templates::media::season(&format!("s{n}"), &title, Some(n));
            let part = edition.part_in(
                &collection,
                &id,
                &episode.title,
                number.as_deref(),
                segments,
            );
            if let Some(known) = page
                .work
                .collections
                .iter()
                .find(|c| c.key == collection.key)
            {
                if known.title != collection.title {
                    return Err(Failure::Stale);
                }
            } else {
                page.work.collections.push(collection);
            }
            part
        } else {
            let mut part = edition.part(&id, &episode.title, segments);
            part.number = number;
            part
        };
        page.work.parts.push(part);
    }
    if after.is_some() || req.cursor.is_some() && page.work.parts.is_empty() {
        return Err(Failure::Stale);
    }
    if page.work.parts.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(page)
}

impl<T: Web> Site for Hosted<T> {
    const ID: &'static str = T::ID;
    const NAME: &'static str = T::NAME;
    const LANG: &'static str = T::LANG;
    const BASE: &'static str = T::BASE;
    const INFO: &'static str = T::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = T::LISTS;
    const NSFW: bool = T::NSFW;
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = T::EXTRACTOR_ROUTING;
    const EXTRACTOR_CHOICES: bool = T::EXTRACTOR_CHOICES;
    const PLAYBACK_STEPS: bool = T::STEPS.is_some();
    fn list(id: &str, n: u32) -> Result<BookPage> {
        T::list(id, n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        T::search(q, n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        T::kind(T::catalog_path(path)?)
    }
    fn details(path: &str) -> Result<BookDetails> {
        Self::kind(path)?;
        let body = fetch::<T>(&format!("{}/{path}", T::BASE))?;
        T::details(path, &body)
    }
    fn episodes(req: &Request) -> Result<Page> {
        let path = &req.work_key;
        Self::kind(path)?;
        let body = fetch::<T>(&format!("{}/{path}", T::BASE))?;
        T::episode_page(req, &body)
    }
    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        if key != T::KEY {
            return Err(Failure::Permission);
        }
        let raw = handle
            .strip_prefix(&format!("builtin.{key}."))
            .ok_or(Failure::Permission)?;
        let stepped = raw.strip_prefix("steps.");
        let (kind, id) = stepped
            .unwrap_or(raw)
            .split_once('.')
            .ok_or(Failure::Permission)?;
        let target = decode(id)?;
        if !T::playable(&target) {
            return Err(Failure::Permission);
        }
        if stepped.is_some() {
            return steps::dispatch::<T>(req, handle, edition(kind)?, &target);
        }
        T::selection(req, edition(kind)?, &target)
    }
}

pub fn watch<T: Web>(html: &str, selector: &str, links: &mut Links) -> Result<()> {
    let choices = rows(html, selector, &[("", "href")], 32)?;
    let next = choices
        .iter()
        .find_map(|row| path::<T>(field(row, 0)?))
        .ok_or(Failure::Unavailable)?;
    let url = format!("{}/{next}", T::BASE);
    let player = fetch::<T>(&url)?;
    html5(&url, &player, T::NAME, T::PLAYER, links)
}

pub fn direct_url(page: &str, src: &str) -> Option<String> {
    let src = text(src, 4096)?;
    if src.starts_with("https://") {
        return Some(src.into());
    }
    if src.contains('\\') || src.chars().any(char::is_whitespace) || src.contains(':') {
        return None;
    }
    utilities::join(page, src).ok()
}

// A Links collector deduplicates by track key. Keep the first key
// unchanged and distinguish a second public origin for the same rendition.
// Repeated controls, renewed query strings and a different path alone
// never manufacture extra identities on the same server.
fn add_control(tracks: &mut Vec<Track>, mut track: Track) {
    use std::hash::{DefaultHasher, Hasher};

    fn host(track: &Track) -> Option<&str> {
        Some(
            track
                .url
                .as_deref()?
                .strip_prefix("https://")?
                .split_once('/')?
                .0,
        )
    }

    if let Some(first) = tracks.iter().find(|v| v.key == track.key) {
        let Some(site) = host(&track) else { return };
        if host(first) == Some(site) {
            return;
        }
        let mut hash = DefaultHasher::new();
        hash.write(site.as_bytes());
        track
            .key
            .push_str(&format!(":mirror-{:016x}", hash.finish()));
        if track.key.len() > 256 || tracks.iter().any(|v| v.key == track.key) {
            return;
        }
    }
    tracks.push(track);
}

pub fn html5(page: &str, body: &str, name: &str, player: &str, links: &mut Links) -> Result<()> {
    for track in html5_tracks(page, body, name, player)? {
        links.add(track)?;
    }
    Ok(())
}

// The root and its controls must both be public. Project them separately
// so a scoped selector is never expanded three times in one host query.
const PUBLIC_MEDIA: &str = concat!(
    ":not([data-drm]):not([data-license]):not([data-encrypted]):not([hidden])",
    ":not(.trailer):not(.ad):not([data-headers]):not([data-cookie])",
    ":not([data-key]):not([data-referer]):not([data-protected]):not([data-premium])"
);
const MEDIA_FIELDS: &[Field] = &[
    ("", "src"),
    ("", "type"),
    ("", "size"),
    ("", "label"),
    ("", "kind"),
    ("", "srclang"),
    ("", "data-quality"),
    ("", "res"),
    ("", "data-src"),
    ("", "data-lazy-src"),
    ("", "title"),
    ("", "lang"),
];

/// Use these same scoped rows with routing::selected when the selected
/// episode also lists separately reviewed extractors. No extra GETs.
pub fn html5_tracks(page: &str, body: &str, name: &str, player: &str) -> Result<Vec<Track>> {
    html5_scoped(page, body, name, player, (None, None))
}

/// Extract media from the already selected canonical movie page. A movie has
/// one stable identity and must not invent episode coordinates to bind files.
/// Series callers must use the episode-scoped helpers above instead.
pub fn html5_movie_tracks(page: &str, body: &str, name: &str, player: &str) -> Result<Vec<Track>> {
    html5_media(page, body, name, player, (None, None), None, true).map(|(_, media)| media.tracks)
}

pub(crate) fn html5_scoped(
    page: &str,
    body: &str,
    name: &str,
    player: &str,
    scope: crate::episode::Coordinates,
) -> Result<Vec<Track>> {
    html5_bound(page, body, name, player, scope).map(|(_, tracks)| tracks)
}

/// A selected episode can also be advertised in a guest's literal stream
/// list. Do not reintroduce files contradicted by public player controls.
pub struct EpisodeMedia {
    pub tracks: Vec<Track>,
    pub conflicts: BTreeSet<String>,
}

type LocalEvidence = fn(&str) -> Option<crate::episode::Coordinates>;

fn media_scope(
    scope: crate::episode::Coordinates,
    label: &str,
    local: Option<LocalEvidence>,
) -> Option<crate::episode::Coordinates> {
    let bound = crate::episode::include(scope, label)?;
    match local {
        Some(parse) => crate::episode::merge(bound, parse(label)?),
        None => Some(bound),
    }
}

/// Bind before deduplication. Guest evidence may narrow the shared episode
/// checks, never replace them. Only the selected public player is inspected.
pub fn html5_for_episode(
    page: &str,
    body: &str,
    name: &str,
    player: &str,
    number: u32,
    local: LocalEvidence,
) -> Result<EpisodeMedia> {
    html5_media(
        page,
        body,
        name,
        player,
        (None, Some(number)),
        Some(local),
        false,
    )
    .map(|(_, media)| media)
}

fn html5_bound(
    page: &str,
    body: &str,
    name: &str,
    player: &str,
    scope: crate::episode::Coordinates,
) -> Result<(crate::episode::Coordinates, Vec<Track>)> {
    html5_media(page, body, name, player, scope, None, false)
        .map(|(observed, media)| (observed, media.tracks))
}

fn html5_media(
    page: &str,
    body: &str,
    name: &str,
    player: &str,
    scope: crate::episode::Coordinates,
    local: Option<LocalEvidence>,
    allow_unscoped_movie: bool,
) -> Result<(crate::episode::Coordinates, EpisodeMedia)> {
    let safe = format!("{player}{PUBLIC_MEDIA}");
    let mut sources = rows(body, &safe, MEDIA_FIELDS, 16)?;
    let [parent] = sources.as_slice() else {
        return Err(Failure::Unavailable);
    };
    let labels = [3, 10].map(|i| field(parent, i).unwrap_or_default());
    if !labels.iter().all(|text| crate::players::public_hint(text)) {
        return Err(Failure::Unavailable);
    }
    let scope = labels
        .into_iter()
        .try_fold(scope, |pos, label| media_scope(pos, label, local));
    if scope.is_none() && local.is_none() && !allow_unscoped_movie {
        return Err(Failure::Stale);
    }
    sources.extend(rows(
        body,
        &format!("{safe} source{PUBLIC_MEDIA}"),
        MEDIA_FIELDS,
        63,
    )?);
    let captions = rows(
        body,
        &format!("{safe} track[src][srclang]{PUBLIC_MEDIA}"),
        MEDIA_FIELDS,
        63,
    )?;
    if sources.len() + captions.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    sources.extend(captions);
    media_controls(page, name, scope, &sources, local, allow_unscoped_movie)
}

fn media_controls(
    page: &str,
    name: &str,
    scope: Option<crate::episode::Coordinates>,
    sources: &[Row],
    local: Option<LocalEvidence>,
    allow_unscoped_movie: bool,
) -> Result<(crate::episode::Coordinates, EpisodeMedia)> {
    use crate::episode;

    let mut conflicts = BTreeSet::new();
    let mut candidates = Vec::new();
    for row in sources {
        let mut values = [0, 8, 9]
            .into_iter()
            .filter_map(|i| field(row, i))
            .filter(|s| *s != "about:blank");
        let Some(url) = values.next().and_then(|src| direct_url(page, src)) else {
            continue;
        };
        if values.any(|v| direct_url(page, v).as_deref() != Some(url.as_str())) {
            continue;
        }
        let label = field(row, 3).unwrap_or_default();
        let title = field(row, 10).unwrap_or_default();
        if !crate::players::public_hint(label) || !crate::players::public_hint(title) {
            continue;
        }
        let bound = if allow_unscoped_movie && scope.is_none() && local.is_none() {
            Some((None, None))
        } else {
            scope.and_then(|initial| {
                [label, title, episode::filename(&url)]
                    .into_iter()
                    .try_fold(initial, |pos, value| media_scope(pos, value, local))
            })
        };
        let Some(bound) = bound else {
            if local.is_some() {
                conflicts.insert(url);
            }
            continue;
        };
        let mime = field(row, 1);
        let track = match (field(row, 4), field(row, 5)) {
            (Some("captions" | "subtitles") | None, Some(lang)) => {
                media::player_language(lang).and_then(|tag| media::caption(&url, tag, mime))
            }
            (None, None) => {
                let quality = [2, 3, 6, 7, 10]
                    .into_iter()
                    .filter_map(|k| field(row, k))
                    .find_map(|raw| {
                        media::quality(raw)
                            .or_else(|| raw.parse::<u32>().ok().filter(|h| (1..=65536).contains(h)))
                    });
                let (hint, multi) = media::audio_hint(&format!("{label} {title}"));
                let lang = field(row, 11).and_then(media::player_language).or(hint);
                let mut file = media::video(&url, mime, name, quality, None, lang, "");
                if let Some(video) = file.as_mut()
                    && multi
                {
                    video.edition = Some("Multi Audio".into());
                }
                file
            }
            _ => None,
        };
        if let Some(track) = track {
            candidates.push((track, bound));
        }
    }
    // Check every occurrence before choosing an episode or collapsing keys.
    // Invalid parents contribute exclusions only, including for literal files.
    if !conflicts.is_empty() {
        candidates.retain(|(track, _)| {
            track
                .url
                .as_ref()
                .is_some_and(|url| !conflicts.contains(url))
        });
    }
    let mut chosen = scope.unwrap_or_default();
    for (track, bound) in &candidates {
        if track.kind == "video" {
            chosen = episode::merge(chosen, *bound).ok_or(Failure::Unavailable)?;
        }
    }
    let mut tracks = Vec::new();
    for (track, evidence) in candidates {
        if episode::merge(chosen, evidence).is_some() {
            add_control(&mut tracks, track);
        }
    }
    Ok((chosen, EpisodeMedia { tracks, conflicts }))
}

#[cfg(test)]
mod movie_scope_tests {
    use super::*;

    #[test]
    fn selected_movie_can_use_public_direct_media_without_episode_coordinates() {
        let mut row = vec![None; MEDIA_FIELDS.len()];
        row[0] = Some("https://media.example.org/feature.mp4".into());
        let (_, media) = media_controls(
            "https://catalog.example.org/feature/",
            "Example",
            None,
            &[row],
            None,
            true,
        )
        .expect("selected movie media should be accepted");
        assert_eq!(media.tracks.len(), 1);
        assert_eq!(
            media.tracks[0].url.as_deref(),
            Some("https://media.example.org/feature.mp4")
        );
    }

    #[test]
    fn episode_scoped_media_rejects_a_mismatched_series_file() {
        fn no_local_evidence(_: &str) -> Option<crate::episode::Coordinates> {
            Some((None, None))
        }
        let mut row = vec![None; MEDIA_FIELDS.len()];
        row[0] = Some("https://media.example.org/show-s01e03.mp4".into());
        let (_, media) = media_controls(
            "https://catalog.example.org/show/episode-2/",
            "Example",
            Some((None, Some(2))),
            &[row],
            Some(no_local_evidence),
            false,
        )
        .expect("mismatched media is denied as a candidate");
        assert!(media.tracks.is_empty());
    }
}

/// Some sites render direct file options in player controls instead of
/// <source> tags. Return descriptors only. Frames and server codes are
/// intentionally left to separately approved extractors.
pub fn option_files(page: &str, rows: &[Row], name: &str, links: &mut Links) -> Result<()> {
    for track in option_tracks(page, rows, name)? {
        links.add(track)?;
    }
    Ok(())
}

pub fn option_tracks(page: &str, rows: &[Row], name: &str) -> Result<Vec<Track>> {
    option_tracks_scoped(page, rows, name, (None, None))
}

pub(crate) fn option_tracks_scoped(
    page: &str,
    rows: &[Row],
    name: &str,
    scope: crate::episode::Coordinates,
) -> Result<Vec<Track>> {
    use crate::episode;

    if rows.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let mut chosen = scope;
    let mut tracks = Vec::new();
    for row in rows {
        let Some(url) = field(row, 0).and_then(|v| direct_url(page, v)) else {
            continue;
        };
        let text = field(row, 1).unwrap_or_default();
        let quality_label = field(row, 2).unwrap_or_default();
        if !crate::players::public_hint(text) || !crate::players::public_hint(quality_label) {
            continue;
        }
        let Some(bound) = [text, quality_label, episode::filename(&url)]
            .into_iter()
            .try_fold(scope, episode::include)
        else {
            continue;
        };
        let label = media::label(text).unwrap_or(name);
        let quality = media::quality(quality_label).or_else(|| media::quality(text));
        let (audio, multi) = media::audio_hint(text);
        if let Some(mut video) = media::video(&url, None, label, quality, None, audio, "") {
            chosen = episode::merge(chosen, bound).ok_or(Failure::Unavailable)?;
            if multi {
                video.edition = Some("Multi Audio".into());
            }
            add_control(&mut tracks, video);
        }
    }
    Ok(tracks)
}

pub fn ordinal(title: &str, markers: &[&str]) -> Option<u32> {
    let mut terms = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty());
    terms.find(|word| markers.iter().any(|m| word.eq_ignore_ascii_case(m)))?;
    let digits: String = terms
        .next()?
        .chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            _ => c,
        })
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests;
