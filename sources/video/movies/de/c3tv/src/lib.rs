// SPDX-License-Identifier: GPL-3.0-or-later
//! MediaCCC event API. A conference event is a single presentation, not
//! a collection of one episode per audio language or encoding.
use europe_video::{
    BroadcastFiles, Fail, Programme, Result, Service, Video, decode, get, https, identifier,
    language, text, video,
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookItem, BookPage},
    templates::{
        media::{Edition, subtitle},
        playback::Links,
    },
};
use serde::Deserialize;
use std::collections::BTreeSet;

const API: &str = "https://api.media.ccc.de";
const EVENTS: &str = "public/events/";
const FRONT: &str = "https://media.ccc.de/v/";
const CDN: &str = "https://cdn.media.ccc.de/";
const POSTER: &str = "https://static.media.ccc.de/";
struct C3;
type Guest = Video<C3>;
omnira_source_sdk::export_extended_source!(Guest);

#[derive(Deserialize)]
struct Feed {
    events: Vec<Row<Card>>,
}

// A malformed sibling must not invalidate an otherwise usable public
// response. Decode each row atomically so bad state or binding fields
// can never turn into a missing (and therefore less restrictive) field.
#[derive(Deserialize)]
#[serde(untagged)]
enum Row<T> {
    Valid(T),
    Invalid(serde::de::IgnoredAny),
}

impl<T> Row<T> {
    fn valid(&self) -> Option<&T> {
        match self {
            Self::Valid(item) => Some(item),
            Self::Invalid(_) => None,
        }
    }
}

#[derive(Deserialize)]
struct Card {
    title: String,
    frontend_link: String,
    thumb_url: Option<String>,
    poster_url: Option<String>,
    persons: Option<Vec<String>>,
}

fn slug(id: &str) -> Option<&str> {
    (identifier(id) && !matches!(id, "recent" | "search" | "popular")).then_some(id)
}

fn path_id(path: &str) -> Result<&str> {
    path.strip_prefix(EVENTS)
        .and_then(slug)
        .ok_or(Fail::Permission)
}

impl Card {
    fn id(&self) -> Option<&str> {
        let url = self.frontend_link.split(['?', '#']).next()?;
        slug(url.strip_prefix(FRONT)?.trim_end_matches('/'))
    }

    fn book(&self, detail: bool) -> Option<BookItem> {
        let id = self.id()?;
        let people = self
            .persons
            .iter()
            .flatten()
            .filter_map(|s| text(s, 96))
            .take(4)
            .collect::<Vec<_>>()
            .join(", ");
        let mut images = [self.thumb_url.as_deref(), self.poster_url.as_deref()];
        if detail {
            images.reverse();
        }
        let cover = images
            .into_iter()
            .flatten()
            .find(|s| s.starts_with(POSTER) && !s.contains('?') && https(s).is_some());
        Some(BookItem {
            key: format!("{API}/{EVENTS}{id}"),
            title: text(&self.title, 256)?.into(),
            author: text(&people, 256).map(str::to_owned),
            cover_url: cover.map(str::to_owned),
        })
    }
}

fn parse_feed(body: &str) -> Result<BookPage> {
    let feed: Feed = decode(body)?;
    let mut seen = BTreeSet::new();
    let books = feed
        .events
        .iter()
        .filter_map(Row::valid)
        .filter_map(|card| card.book(false))
        .filter(|v| seen.insert(v.key.clone()))
        .take(128)
        .collect();
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

#[derive(Deserialize)]
struct Event {
    #[serde(flatten)]
    restrictions: Restrictions,
    #[serde(flatten)]
    card: Card,
    url: Option<String>,
    description: Option<String>,
    tags: Option<Vec<String>>,
    release_date: Option<String>,
    recordings: Option<Vec<Row<Recording>>>,
}

#[derive(Deserialize)]
struct Restrictions {
    private: Option<serde_json::Value>,
    drm: Option<serde_json::Value>,
    blocked: Option<serde_json::Value>,
    protected: Option<serde_json::Value>,
    #[serde(alias = "requiresLogin")]
    requires_login: Option<serde_json::Value>,
}

impl Restrictions {
    fn denied(&self) -> bool {
        [
            &self.private,
            &self.drm,
            &self.blocked,
            &self.protected,
            &self.requires_login,
        ]
        .into_iter()
        .flatten()
        .any(|v| v != false)
    }
}

#[derive(Deserialize)]
struct Recording {
    #[serde(flatten)]
    restrictions: Restrictions,
    mime_type: String,
    filename: Option<String>,
    state: Option<String>,
    language: Option<String>,
    event_url: Option<String>,
    recording_url: Option<String>,
    url: Option<String>,
    high_quality: Option<bool>,
    width: Option<u32>,
    height: Option<u32>,
}

fn event(body: &str, id: &str) -> Result<Event> {
    let item: Event = decode(body)?;
    if item.card.id() != Some(id)
        || item.url.as_deref().is_some_and(|link| {
            !link
                .strip_prefix("https://api.media.ccc.de/public/events/")
                .is_some_and(identifier)
        })
    {
        return Err(Fail::Stale);
    }
    if item.restrictions.denied() {
        return Err(Fail::Permission);
    }
    Ok(item)
}

fn load(id: &str) -> Result<Event> {
    let slug = slug(id).ok_or(Fail::Permission)?;
    let (body, clock) = europe_video::get_timed(&format!("{API}/{EVENTS}{slug}"))?;
    let selected = event(&body, slug)?;
    clock.window(selected.release_date.as_deref(), None)?;
    Ok(selected)
}

fn add_recordings(item: &Event, links: &mut Links) -> Result<()> {
    let mut files = BroadcastFiles::default();
    let rows = item
        .recordings
        .iter()
        .flatten()
        .take(256)
        .filter_map(Row::valid);
    // An unmarked duplicate cannot recover a protected file. The API
    // record itself is metadata, even when the row has a video MIME type.
    let mut denied = BTreeSet::new();
    for row in rows.clone().filter(|r| r.restrictions.denied()) {
        for link in [row.recording_url.as_deref(), row.url.as_deref()]
            .into_iter()
            .flatten()
        {
            if let Some(path) = link.split('?').next() {
                denied.insert(path);
            }
        }
    }
    for row in rows {
        if row.restrictions.denied() {
            continue;
        }
        if row
            .event_url
            .as_ref()
            .is_some_and(|s| Some(s) != item.url.as_ref())
        {
            continue;
        }
        let mime = row.mime_type.split(';').next().unwrap_or_default().trim();
        let (caption, kind) = match mime.to_ascii_lowercase().as_str() {
            "video/mp4" => (false, "mp4"),
            "video/webm" => (false, "webm"),
            "application/vnd.apple.mpegurl" | "application/x-mpegurl" => (false, "hls"),
            "text/vtt" => (true, "vtt"),
            "application/x-subrip" | "text/srt" | "text/x-srt" => (true, "srt"),
            _ => continue,
        };
        let on_event_cdn = row.event_url.is_some()
            && row
                .recording_url
                .as_deref()
                .is_some_and(|link| link.starts_with(CDN));
        if kind == "hls"
            && (!on_event_cdn
                || row
                    .recording_url
                    .as_deref()
                    .and_then(europe_video::format_from_url)
                    != Some("hls"))
        {
            continue;
        }
        match row.state.as_deref() {
            None | Some("released") => {}
            Some("new") if on_event_cdn => {}
            // The public conference player labels community subtitles
            // awaiting correction as drafts. Never admit a draft video.
            Some("draft")
                if caption
                    && on_event_cdn
                    && row.event_url.as_deref().is_some_and(|id| {
                        id.starts_with("https://api.media.ccc.de/public/events/")
                    })
                    && row.recording_url.as_deref().is_some_and(|link| {
                        !link.contains('?') && europe_video::format_from_url(link) == Some(kind)
                    }) => {}
            _ => continue,
        }
        let lang = row.language.as_deref().and_then(language).unwrap_or("und");
        // A released event may publish a CDN file in url. An explicit but
        // unusable recording_url must never redirect video selection.
        let file = row.recording_url.as_deref().and_then(https);
        let candidate = if caption {
            file.into_iter()
                .chain(row.url.as_deref().and_then(https))
                .find(|u| europe_video::format_from_url(u) == Some(kind))
                .or_else(|| {
                    file.filter(|u| {
                        !u.starts_with(API) && europe_video::format_from_url(u).is_none()
                    })
                })
        } else {
            file.filter(|u| europe_video::format_from_url(u).is_none_or(|fmt| fmt == kind))
                .or_else(|| {
                    if row.recording_url.is_some()
                        || row.event_url.is_none()
                        || row.state.as_deref() != Some("released")
                    {
                        return None;
                    }
                    row.url.as_deref().and_then(https).filter(|u| {
                        u.starts_with(CDN)
                            && !u.contains('?')
                            && europe_video::format_from_url(u) == Some(kind)
                    })
                })
        };
        let Some(url) = candidate else {
            continue;
        };
        if url.starts_with("https://api.media.ccc.de/")
            || url
                .split('?')
                .next()
                .is_some_and(|path| denied.contains(path))
            || europe_video::media_format(url, mime) != Some(kind)
        {
            continue;
        }
        let record_id = row
            .url
            .as_deref()
            .and_then(|url| url.strip_prefix("https://api.media.ccc.de/public/recordings/"))
            .filter(|s| identifier(s))
            .or(row.filename.as_deref());
        if caption {
            files.offer(
                subtitle(&format!("sub-{lang}-{kind}"), lang, kind, url.into()),
                record_id,
            );
            continue;
        }
        let size = row
            .width
            .zip(row.height)
            .filter(|(w, h)| (1..=65536).contains(w) && (1..=65536).contains(h));
        // MediaCCC publishes height independently of width. A second
        // recording can be a different tier of the same format and language.
        let height = row.height.filter(|h| (1..=65536).contains(h));
        let mut quality = height.map_or_else(|| kind.to_uppercase(), |h| format!("{h}p {kind}"));
        let tier = match row.high_quality {
            Some(true) => "HQ",
            Some(false) => "Standard",
            None => "",
        };
        if !tier.is_empty() {
            quality.push(' ');
            quality.push_str(tier);
        }
        let key = format!("rec-{lang}-{kind}-{}", size.map_or(0, |(_, h)| h));
        let mut track = video(&key, &format!("{quality} · {lang}"), url, kind)?;
        track.language = Some(lang.into());
        if let Some((w, h)) = size {
            track.width = Some(w);
            track.height = Some(h);
        }
        files.offer_variant(track, record_id, Some(&quality));
    }
    files.publish(links)
}

impl Service for C3 {
    const VERSION: u32 = 6;
    const ID: &'static str = "org.omnira.de.c3tv";
    const NAME: &'static str = "C3TV";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str =
        "Konferenzvorträge und veröffentlichte Aufzeichnungen von media.ccc.de.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[("latest", "Aktuelle Vorträge")];
    const ORIGINS: &'static [&'static str] = &[API];
    const PROVIDER: &'static str = "c3tv";
    const RESOLVER: &'static str = API;
    const OPTIONAL_FEATURES: &'static [omnira_source_sdk::capabilities::Feature] =
        &[europe_video::publication::TIME_UTILITY];
    fn supports(id: &str, series: bool) -> bool {
        !series && slug(id).is_some()
    }
    fn browse(_: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        parse_feed(&get(&format!("{API}/{EVENTS}recent"))?)
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Err(Fail::Unsupported);
        }
        parse_feed(&get(&format!("{API}/{EVENTS}search?q={query}"))?)
    }
    fn details(path: &str) -> Result<BookDetails> {
        let e = load(path_id(path)?)?;
        let book = e.card.book(true).ok_or(Fail::InvalidResponse)?;
        let mut tags = BTreeSet::new();
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            description: e
                .description
                .filter(|s| s.len() <= 16_384 && !s.trim().is_empty()),
            status: None,
            genres: e
                .tags
                .iter()
                .flatten()
                .filter_map(|s| text(s, 96))
                .filter(|s| tags.insert(*s))
                .take(32)
                .map(str::to_owned)
                .collect(),
        })
    }
    fn edition(path: &str) -> Result<Edition<'static>> {
        path_id(path)?;
        Ok(Edition::movie())
    }
    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let id = path_id(path)?;
        let e = load(id)?;
        add_recordings(&e, &mut Links::default())?;
        Ok(vec![Programme::single(id, &e.card.title)])
    }
    fn selected(id: &str, series: bool, links: &mut Links) -> Result<()> {
        if series {
            return Err(Fail::Permission);
        }
        add_recordings(&load(id)?, links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use europe_video::{Fail, Service, Video};
    use omnira_source_sdk::{ExtendedSource, Source, content::Request, templates::media::Edition};

    const EVENT: &str = r#"{
        "title":"Talk","frontend_link":"https://media.ccc.de/v/event-1",
        "url":"https://api.media.ccc.de/public/events/101","persons":["A"],"tags":["Open"],
        "recordings":[
            {"state":"released","mime_type":"video/mp4","language":"deu","width":1280,"height":720,"recording_url":"https://media.example.test/hd.mp4"},
            {"state":"released","mime_type":"video/webm","language":"eng","recording_url":"https://media.example.test/translated.webm"},
            {"mime_type":"text/vtt","language":"de","recording_url":"https://media.example.test/de.vtt"},
            {"mime_type":"video/mp4","event_url":"https://api.media.ccc.de/public/events/102","recording_url":"https://media.example.test/wrong.mp4"},
            {"mime_type":"video/mp4","state":"pending","recording_url":"https://media.example.test/pending.mp4"},
            {"mime_type":"video/mp4","recording_url":"https://user@media.example.test/private.mp4"},
            {"mime_type":"audio/ogg","recording_url":"https://media.example.test/audio.ogg"}
        ]
    }"#;

    #[test]
    fn recent_and_search_keep_the_public_slug_and_discard_cross_origin_rows() {
        let feed = format!(
            r#"{{"events":[{EVENT},{EVENT},{{"title":"Bad","frontend_link":"https://other.test/v/event-1"}}]}}"#
        );
        let page = parse_feed(&feed).expect("feed");
        assert!(!page.has_next_page);
        assert_eq!(page.books.len(), 1);
        assert_eq!(page.books[0].key, format!("{API}/public/events/event-1"));
        let site = Video::<C3>::default();
        assert_eq!(site.manifest().id, "org.omnira.de.c3tv");
        let key = "public/events/event-1";
        let request = Request {
            work_key: key.into(),
            part_key: None,
            asset_key: None,
            cursor: None,
        };
        let offline = site.content(&request).expect("offline index");
        assert!(offline.work.parts.is_empty());
        assert_eq!(offline.work.key, key);
        assert!(C3::edition("public/events/../recent").is_err());
        assert!(C3::edition("public/events/recent").is_err());
    }

    #[test]
    fn selected_recordings_are_scoped_and_keep_quality_and_captions() {
        assert!(matches!(event(EVENT, "event-2"), Err(Fail::Stale)));
        let record = event(EVENT, "event-1").expect("same event");
        let mut links = Links::default();
        add_recordings(&record, &mut links).expect("recordings");
        let segment = links.segment(Edition::movie(), "video").expect("video");
        assert_eq!(segment.tracks.len(), 3);
        assert_eq!(segment.tracks[0].height, Some(720));
        assert_eq!(segment.tracks[1].language.as_deref(), Some("eng"));
        assert_eq!(segment.tracks[2].kind, "subtitle");
        assert!(segment.tracks.iter().all(|t| !t.download && !t.cast));
    }

    #[test]
    fn height_only_recordings_and_published_text_file_remain_available() {
        let item = event(r#"{
            "title":"Talk", "frontend_link":"https://media.ccc.de/v/event-1",
            "recordings":[
                {"mime_type":"video/mp4","height":720,"language":"deu","high_quality":false,
                 "recording_url":"https://cdn.test/regular.mp4"},
                {"mime_type":"video/mp4","height":720,"language":"deu","high_quality":true,
                 "recording_url":"https://cdn.test/high.mp4"},
                {"mime_type":"text/vtt","language":"de","recording_url":"https://cdn.test/record/41",
                 "url":"https://cdn.test/track.vtt"},
                {"mime_type":"text/vtt","state":"pending","url":"https://cdn.test/draft.vtt"}
            ]
        }"#, "event-1").unwrap();
        let mut links = Links::default();
        add_recordings(&item, &mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 3);
        // The stable primary depends on file identity, not feed order.
        assert!(tracks[..2].iter().any(|t| t.key == "rec-deu-mp4-0"));
        assert!(
            tracks[..2]
                .iter()
                .any(|t| t.key.starts_with("rec-deu-mp4-0.file-"))
        );
        assert!(tracks[0].label.contains("720p"));
        assert!(tracks[1].label.contains("HQ"));
        assert_eq!(tracks[1].width, None);
        assert_eq!(tracks[2].url.as_deref(), Some("https://cdn.test/track.vtt"));
    }

    #[test]
    fn independent_recordings_and_corrections_survive_same_quality() {
        let item = event(r#"{
            "title":"Talk","frontend_link":"https://media.ccc.de/v/event-1",
            "url":"https://api.media.ccc.de/public/events/22",
            "recordings":[
                {"mime_type":"video/mp4","filename":"a.mp4","recording_url":"https://cdn.test/a.mp4"},
                {"mime_type":"video/mp4","filename":"b.mp4","recording_url":"https://cdn.test/b.mp4"},
                {"mime_type":"text/vtt","recording_url":"https://cdn.test/a.vtt"},
                {"mime_type":"text/vtt","recording_url":"https://cdn.test/b.vtt"},
                {"mime_type":"video/mp4","state":"draft","recording_url":"https://cdn.test/draft.mp4"},
                {"mime_type":"text/vtt","event_url":"https://api.media.ccc.de/public/events/23",
                 "recording_url":"https://cdn.test/foreign.vtt"}
            ]
        }"#, "event-1").unwrap();
        let mut links = Links::default();
        add_recordings(&item, &mut links).unwrap();
        let rows = links.segment(Edition::movie(), "video").unwrap().tracks;
        assert_eq!(rows.len(), 4);
        assert_ne!(rows[0].key, rows[1].key);
        assert_ne!(rows[2].key, rows[3].key);
        assert!(!C3::supports("event-1", true));
    }
}
