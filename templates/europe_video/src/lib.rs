// SPDX-License-Identifier: GPL-3.0-or-later
//! Public, anonymous on-demand video. Services own the catalog and response
//! parsers. This adapter only binds the SDK and the host-reviewed selection.
// Share the SDK-only track rules without depending on a second guest or
// changing the version of the standalone published SDK.
#[path = "../../cloud_video/src/factory/clear.rs"]
mod clear;
mod files;
#[path = "../../cloud_video/src/factory/publication.rs"]
pub mod publication;
mod servers;
pub use clear::{Alternatives, file_format as format_from_url, media_format};
pub use files::BroadcastFiles;
pub use omnira_source_sdk::capabilities::Failure as Fail;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, Feature, PLAYBACK_INDEX, PLAYBACK_LINKS, PREFERENCES, RESOLVE,
    },
    content::{Page, Request, Track, Work},
    host::{http, settings, utilities},
    preferences::Schema,
    protocol::*,
    simple::encode_query_component,
    templates::{
        media::{self, Edition},
        playback::Links,
    },
};
pub use servers::{Server, direct};
use std::{collections::BTreeSet, marker::PhantomData};

pub type Result<T> = std::result::Result<T, Fail>;

pub const PLAYBACK_EDITIONS: Feature = Feature::new("host.playback_editions", 1);
const JSON_PROJECTION: Feature = Feature::new("host.json_projection", 1);

pub trait Service {
    const VERSION: u32 = 3;
    const ID: &'static str;
    const NAME: &'static str;
    const LANGUAGE: &'static str;
    const DESCRIPTION: &'static str;
    const SECTIONS: &'static [(&'static str, &'static str)];
    const HOME_FIELDS: &'static [&'static str] = &[];
    // The first origin owns book keys. A provider lookup can only use the
    // separately reviewed origin and never receives a service credential.
    const ORIGINS: &'static [&'static str];
    const PROVIDER: &'static str;
    const RESOLVER: &'static str;

    /// Alternative servers must be registered separately, even if they
    /// share a resolver origin. A declaration does not approve a request.
    const ADDITIONAL_SERVERS: &'static [Server] = &[];
    const OPTIONAL_FEATURES: &'static [Feature] = &[];

    fn supports(_id: &str, _series: bool) -> bool {
        true
    }

    fn selected_response(
        request: &Request,
        server: Server,
        id: &str,
        series: bool,
    ) -> Result<Page> {
        direct(request, server, id, series)
    }

    fn browse(section: &str, page: u32) -> Result<BookPage>;
    fn search(encoded: &str, page: u32) -> Result<BookPage>;
    fn details(path: &str) -> Result<BookDetails>;
    fn edition(path: &str) -> Result<Edition<'static>>;
    fn programmes(path: &str) -> Result<Vec<Programme>>;
    fn selected(id: &str, series: bool, links: &mut Links) -> Result<()>;
}

pub struct Video<T>(PhantomData<T>);

impl<T> Default for Video<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<T: Service> Source for Video<T> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: T::ID.into(),
            name: T::NAME.into(),
            lang: T::LANGUAGE.into(),
            version: T::VERSION,
            nsfw: false,
            base_urls: T::ORIGINS.iter().copied().map(String::from).collect(),
            supports_latest: T::SECTIONS.iter().any(|(k, _)| *k == "latest"),
            description: T::DESCRIPTION.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        T::SECTIONS
            .iter()
            .map(|&(id, label)| Listing {
                id: id.into(),
                label: label.into(),
            })
            .collect()
    }

    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        if !filters.is_empty() || !T::SECTIONS.iter().any(|(k, _)| *k == id) {
            return Err(Fail::Unsupported.into());
        }
        if !(1..=1000).contains(&page) {
            return Err(Fail::InvalidResponse.into());
        }
        T::browse(id, page).map_err(Into::into)
    }

    fn search(
        &self,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        let query = query.trim();
        if !filters.is_empty() {
            return Err(Fail::Unsupported.into());
        }
        if !(1..=1000).contains(&page) || text(query, 256).is_none() {
            return Err(Fail::InvalidResponse.into());
        }
        T::search(&encode_query_component(query), page).map_err(Into::into)
    }

    fn get_book_details(&self, key: &str) -> std::result::Result<BookDetails, String> {
        let path = key
            .strip_prefix(T::ORIGINS[0])
            .and_then(|tail| tail.strip_prefix('/'))
            .ok_or(Fail::Permission)?;
        T::edition(path)?;
        let details = T::details(path)?;
        if details.key != key {
            return Err(Fail::Stale.into());
        }
        Ok(details)
    }

    fn get_chapters(&self, _: &str, _: Option<u32>) -> std::result::Result<ChapterPage, String> {
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> std::result::Result<Vec<ChapterPageContent>, String> {
        Err(Fail::Unsupported.into())
    }
}

impl<T: Service> ExtendedSource for Video<T> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut capabilities = vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            PLAYBACK_LINKS.required(),
            PREFERENCES.required(),
            Feature::new("source.playback_services", 1).required(),
            Feature::new("source.playback_providers", 1).required(),
        ];
        if !T::HOME_FIELDS.is_empty() {
            capabilities.push(JSON_PROJECTION.optional());
        }
        for feature in T::OPTIONAL_FEATURES {
            if !capabilities
                .iter()
                .any(|item| item.id == feature.id && item.version == feature.version)
            {
                capabilities.push(feature.optional());
            }
        }
        capabilities
    }

    fn preferences(&self) -> Result<Schema> {
        Ok(Schema {
            version: 1,
            items: vec![],
        })
    }

    fn content(&self, request: &Request) -> Result<Page> {
        if request.cursor.is_some() || request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Fail::Unsupported);
        }
        let kind = T::edition(&request.work_key)?.work_kind;
        Ok(Work::playback_catalog(&request.work_key, kind, T::NAME).into())
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        if request.playback_links()?.is_none() {
            if request.part_key.is_some() || request.asset_key.is_some() {
                return Err(Fail::Unsupported);
            }
            let edition = T::edition(&request.work_key)?;
            return index::<T>(request, edition, T::programmes(&request.work_key)?);
        };
        let page = servers::Registry::for_service::<T>()?.resolve(
            request,
            settings::get("playback.provider").as_deref(),
            T::selected_response,
        )?;
        if page.work.parts[0].segments.len() > 1
            && (!T::OPTIONAL_FEATURES.contains(&PLAYBACK_EDITIONS)
                || !PLAYBACK_EDITIONS.supported())
        {
            return Err(Fail::Unsupported);
        }
        Ok(page)
    }
}

/// The media identity belongs to the programme, independent of the current
/// language track, playlist, signed address or the ordering of the catalog.
pub struct Programme {
    pub id: String,
    pub title: String,
    pub number: Option<u32>,
    pub season: Option<u32>,
}

impl Programme {
    pub fn single(id: &str, title: &str) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            number: None,
            season: None,
        }
    }
}

pub fn index<T: Service>(
    request: &Request,
    edition: Edition<'_>,
    rows: Vec<Programme>,
) -> Result<Page> {
    if rows.is_empty() {
        return Err(Fail::Unavailable);
    }
    let movie = edition.work_kind == "movie";
    if request.part_key.is_some()
        || request.asset_key.is_some()
        || edition.primary != "video"
        || !matches!(
            (edition.work_kind, edition.part_kind),
            ("movie", "movie") | ("series", "episode")
        )
        || rows.len() > 1024
        || (movie && rows.len() != 1)
    {
        return Err(Fail::InvalidResponse);
    }
    let registry = servers::Registry::for_service::<T>()?;
    // Reject a reused ID anywhere in the bounded index, including on the
    // far side of a page boundary. Never bind a server by row position.
    let mut seen = BTreeSet::new();
    for item in &rows {
        if !identifier(&item.id) || !seen.insert(&item.id) || text(&item.title, 256).is_none() {
            return Err(Fail::InvalidResponse);
        }
    }
    let start = match request.cursor.as_deref() {
        None => 0,
        Some(value) => {
            let (offset, key) = value.split_once('.').ok_or(Fail::Stale)?;
            let n = offset.parse::<usize>().map_err(|_| Fail::Stale)?;
            if n == 0 || n >= rows.len() || rows[n - 1].id != key {
                return Err(Fail::Stale);
            }
            n
        }
    };
    let mut work = edition.work(&request.work_key, T::NAME, vec![]);
    let mut seasons = BTreeSet::new();
    for (pos, item) in rows.iter().enumerate() {
        if pos < start {
            continue;
        }
        if work.parts.len() == 256
            || (seasons.len() == 128 && item.season.is_some_and(|n| !seasons.contains(&n)))
        {
            break;
        }
        let tracks = registry.offers(&mut work, &item.id, !movie)?;
        let segments = if tracks.is_empty() {
            Vec::new()
        } else {
            vec![edition.segment("video", tracks)]
        };
        let mut part = edition.part(&format!("item-{}", item.id), &item.title, segments);
        part.number = item.number.map(|n| n.to_string());
        if let Some(n) = item.season {
            let key = format!("season-{n}");
            if seasons.insert(n) {
                work.collections
                    .push(media::season(&key, &n.to_string(), Some(n)));
            }
            part.collection_key = Some(key);
        }
        work.parts.push(part);
    }
    let end = start + work.parts.len();
    let next_cursor = (end < rows.len()).then(|| format!("{end}.{}", rows[end - 1].id));
    Ok(Page { work, next_cursor })
}

pub fn get(url: &str) -> Result<String> {
    get_projected(url, &[])
}

/// Keep only the timestamp of the very same anonymous response. No
/// authority is carried to a different programme or origin.
pub fn get_timed(url: &str) -> Result<(String, publication::ResponseTime)> {
    get_timed_projected(url, &[])
}

/// Preserve the response date when the host projects a large public
/// catalogue. A refused projection is never retried without its mask.
pub fn get_timed_projected(
    url: &str,
    paths: &[&str],
) -> Result<(String, publication::ResponseTime)> {
    let mask = (!paths.is_empty() && JSON_PROJECTION.supported()).then_some(paths);
    let mut time = publication::ResponseTime::default();
    let body = anonymous_get(url, mask, utilities::run::<bool>, |request| {
        let reply = http::request(request)?;
        time = publication::ResponseTime::from_response(&reply);
        Ok(reply)
    })?;
    Ok((body, time))
}

/// Select fields for this response only. Older hosts receive the same
/// anonymous request; a rejected projection is never retried unmasked.
pub fn get_projected(url: &str, paths: &[&str]) -> Result<String> {
    let mask = (!paths.is_empty() && JSON_PROJECTION.supported()).then_some(paths);
    anonymous_get(url, mask, utilities::run::<bool>, http::request)
}

fn anonymous_get(
    url: &str,
    mask: Option<&[&str]>,
    select: impl FnOnce(&str, &serde_json::Value) -> std::result::Result<bool, String>,
    send: impl FnOnce(&HostHttpRequest) -> std::result::Result<HostHttpResponse, String>,
) -> Result<String> {
    if url.len() > 4096 || !url.starts_with("https://") {
        return Err(Fail::Permission);
    }
    let mut req = HostHttpRequest::get(url);
    req.allow_redirects = false;
    req.use_cookies = false;
    let failure = |e: String| match e.as_str() {
        "source.authentication" => Fail::Authentication,
        "source.verification" => Fail::Verification,
        "source.rate_limited" => Fail::RateLimited,
        "source.permission" => Fail::Permission,
        "source.invalid_response" | "source.limit" => Fail::InvalidResponse,
        "source.unsupported" => Fail::Unsupported,
        "source.removed" => Fail::Removed,
        "source.stale" => Fail::Stale,
        "source.unavailable" => Fail::Unavailable,
        "source.region" => Fail::Region,
        "source.subscription" => Fail::Subscription,
        "source.expired" => Fail::Expired,
        _ => Fail::Network,
    };
    if let Some(paths) = mask
        && !select("json_projection", &serde_json::json!({"paths": paths})).map_err(failure)?
    {
        return Err(Fail::Unsupported);
    }
    let reply = send(&req).map_err(failure)?;
    if reply.final_url != req.url {
        return Err(Fail::Permission);
    }
    match reply.status {
        200 if reply.body.len() <= 2 * 1024 * 1024 => Ok(reply.body),
        200 => Err(Fail::InvalidResponse),
        401 => Err(Fail::Authentication),
        402 => Err(Fail::Subscription),
        300..=399 | 403 => Err(Fail::Permission),
        404 | 410 => Err(Fail::Removed),
        429 => Err(Fail::RateLimited),
        451 => Err(Fail::Region),
        _ => Err(Fail::Unavailable),
    }
}

pub fn decode<T: serde::de::DeserializeOwned>(body: &str) -> Result<T> {
    serde_json::from_str(body).map_err(|_| Fail::InvalidResponse)
}

pub fn identifier(s: &str) -> bool {
    (1..=190).contains(&s.len())
        && !s.starts_with('.')
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

pub fn text(s: &str, limit: usize) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty() && s.len() <= limit && !s.chars().any(char::is_control)).then_some(s)
}

pub fn language(s: &str) -> Option<&str> {
    (s.len() <= 32
        && s.split(['-', '_'])
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric())))
    .then_some(s)
}

/// A callback is a candidate for separate media-origin review, never a guest
/// request grant. Do not normalize foreign schemes or expose URL query data.
pub fn https(s: &str) -> Option<&str> {
    if s.len() > 4096
        || !s.is_ascii()
        || s.contains(['\\', '#', '"', '<', '>'])
        || s.as_bytes().windows(3).any(|seq| {
            matches!(seq, [b'%', b'0'|b'1', c] if c.is_ascii_hexdigit())
                || matches!(seq, [b'%', b'7', b'f' | b'F'] | [b'%', b'5', b'c' | b'C'])
        })
        || s.bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return None;
    }
    let (host, tail) = s.strip_prefix("https://")?.split_once('/')?;
    let path = tail.split('?').next()?;
    if path.is_empty()
        || path.split('/').any(|p| {
            matches!(p, "." | "..")
                || p.eq_ignore_ascii_case("%2e")
                || p.eq_ignore_ascii_case(".%2e")
                || p.eq_ignore_ascii_case("%2e.")
                || p.eq_ignore_ascii_case("%2e%2e")
        })
        || host.len() > 253
        || !host.contains('.')
        || host.ends_with(".local")
        || host.ends_with(".localhost")
        || !host
            .rsplit('.')
            .next()?
            .bytes()
            .all(|b| b.is_ascii_lowercase())
        || host.split('.').any(|label| {
            !(1..=63).contains(&label.len())
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return None;
    }
    Some(s)
}

pub fn video(key: &str, label: &str, url: &str, format: &str) -> Result<Track> {
    if !matches!(format, "mp4" | "webm" | "hls") || https(url).is_none() {
        return Err(Fail::Permission);
    }
    let mut track = Track::file(key, "video", label, url.into());
    track.seekable = true;
    track.format = Some(format.into());
    track.adaptive = format == "hls";
    Ok(track)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, collections::BTreeMap};

    const URL: &str = "https://catalog.example.org/home";

    #[test]
    fn optional_mask_precedes_only_the_selected_anonymous_get() {
        let fields = ["items.*.title"];
        for mask in [Some(fields.as_slice()), None] {
            let selected = Cell::new(false);
            let result = anonymous_get(
                URL,
                mask,
                |name, input| {
                    assert_eq!(name, "json_projection");
                    assert_eq!(input, &serde_json::json!({"paths":["items.*.title"]}));
                    selected.set(true);
                    Ok(true)
                },
                |req| {
                    assert_eq!(selected.get(), mask.is_some());
                    assert_eq!(req.url, URL);
                    assert_eq!(req.method, "GET");
                    assert!(!req.use_cookies && !req.allow_redirects);
                    assert!(req.headers.is_empty() && req.body.is_none());
                    Ok(HostHttpResponse {
                        status: 200,
                        final_url: req.url.clone(),
                        headers: BTreeMap::new(),
                        body: "{}".into(),
                    })
                },
            );
            assert_eq!(result.as_deref(), Ok("{}"));
        }
    }

    #[test]
    fn rejected_selection_never_sends_an_unmasked_request() {
        for (answer, expected) in [
            (Ok(false), Fail::Unsupported),
            (Err("source.permission".to_owned()), Fail::Permission),
        ] {
            let result = anonymous_get(
                URL,
                Some(&["items.title"]),
                |_, _| answer,
                |_| panic!("selection was rejected"),
            );
            assert_eq!(result, Err(expected));
        }
    }
}

#[cfg(test)]
mod index_cases {
    use super::*;

    struct Station;
    impl Service for Station {
        const ID: &'static str = "org.example.station";
        const NAME: &'static str = "Station";
        const LANGUAGE: &'static str = "de";
        const DESCRIPTION: &'static str = "Fixtures";
        const SECTIONS: &'static [(&'static str, &'static str)] = &[("popular", "Popular")];
        const ORIGINS: &'static [&'static str] = &["https://station.example"];
        const PROVIDER: &'static str = "public";
        const RESOLVER: &'static str = "https://station.example";
        fn browse(_: &str, _: u32) -> Result<BookPage> {
            panic!("offline index")
        }
        fn search(_: &str, _: u32) -> Result<BookPage> {
            panic!("offline index")
        }
        fn details(_: &str) -> Result<BookDetails> {
            panic!("offline index")
        }
        fn edition(_: &str) -> Result<Edition<'static>> {
            Ok(Edition::series())
        }
        fn programmes(_: &str) -> Result<Vec<Programme>> {
            panic!("offline index")
        }
        fn supports(id: &str, _: bool) -> bool {
            id != "item0"
        }
        fn selected(_: &str, _: bool, _: &mut Links) -> Result<()> {
            panic!("no selected server")
        }
    }

    fn episodes() -> Vec<Programme> {
        (0..257)
            .map(|n| Programme {
                id: format!("item{n}"),
                title: format!("Episode {n}"),
                number: Some(n),
                season: Some(0),
            })
            .collect()
    }

    #[test]
    fn reject_id_reuse_across_page_boundary_before_publishing_any_choice() {
        let mut rows = episodes();
        rows[256].id = rows[0].id.clone();
        let request = Request {
            work_key: "show".into(),
            ..Request::default()
        };
        assert!(matches!(
            index::<Station>(&request, Edition::series(), rows),
            Err(Fail::InvalidResponse)
        ));
    }

    #[test]
    fn explicitly_unsupported_items_stay_visible_without_fabricating_a_server() {
        let mut request = Request {
            work_key: "show".into(),
            ..Request::default()
        };
        let first = index::<Station>(&request, Edition::series(), episodes()).unwrap();
        assert!(first.work.parts[0].segments.is_empty());
        assert_eq!(first.work.parts[0].number.as_deref(), Some("0"));
        request.cursor = first.next_cursor;
        let last = index::<Station>(&request, Edition::series(), episodes()).unwrap();
        assert_eq!(last.work.collections[0].number, Some(0));
        let selected = &last.work.parts[0].segments[0].tracks[0];
        assert_eq!(
            selected.deferred_key.as_deref(),
            Some("links.v1.builtin.public.s.item256")
        );
        let mut shifted = episodes();
        shifted.swap(254, 255);
        assert!(matches!(
            index::<Station>(&request, Edition::series(), shifted),
            Err(Fail::Stale)
        ));
    }

    #[test]
    fn a_response_limit_cannot_be_retried_as_a_network_failure() {
        let result = anonymous_get(
            "https://station.example/feed",
            None,
            |_, _| panic!("no projection"),
            |_| Err("source.limit".into()),
        );
        assert_eq!(result, Err(Fail::InvalidResponse));
    }
}
