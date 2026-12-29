// SPDX-License-Identifier: GPL-3.0-or-later
//! Synthetic guest using both callback and handoff routes. All inputs are
//! local. Production guests get the selection through factory::selected,
//! never through this test module's access to the private parser.

use super::{handoff_page, parse};
use crate::{
    embedded,
    factory::{self, Cloudstream, Extractor, Factory, Index, Selected, Server},
    identity::{Episode, Ids, Kind, Namespace, Selection},
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure},
    content::{Page, Request, Track, Work},
    discovery::Query,
    protocol::{BookDetails, BookItem, BookPage, FilterValue, Listing, SourceManifest},
    templates::{media::subtitle, playback::Links},
};

const BASE: &str = "https://catalog.example";
const SERIES: &str = "series/tt0000011";
const DIRECT: &str = r#"window.player = {
    id: 'tt0000011:2:3', cut: 'sub', file: 'v3',
    videos: [
        {width: 1280, height: 720, src: 'https://video.example/v3-720.mp4'},
        {width: 1920, height: 1080, src: 'https://video.example/v3-1080.mp4'},
    ],
    en: 'https://video.example/v3-en.vtt',
    mirrors: [
        {server: 'east', file: 'a3', expiry: 2400000000},
        {server: 'west', file: 'b3', expiry: 2400000000},
    ],
};"#;
const EMBED: &str = r#"{"id":"tt0000011:2:3","cut":"sub","file":"e3","host":"embed.example"}"#;

#[derive(Default)]
struct Demo;

fn title(key: &str) -> Result<&'static str, Failure> {
    match key {
        SERIES => Ok("First"),
        "series/tt0000012" => Ok("Second"),
        _ => Err(Failure::Removed),
    }
}

fn books(page: u32, query: Option<&str>) -> Result<BookPage, Failure> {
    let mut results = Vec::new();
    for key in [SERIES, "series/tt0000012"] {
        let title = title(key)?;
        if query.is_none_or(|q| title.eq_ignore_ascii_case(q)) {
            results.push(BookItem {
                key: format!("{BASE}/{key}"),
                title: title.into(),
                author: None,
                cover_url: None,
            });
        }
    }
    let offset = page.checked_sub(1).ok_or(Failure::InvalidResponse)? as usize;
    Ok(BookPage {
        has_next_page: results.len() > offset + 1,
        books: results.into_iter().skip(offset).take(1).collect(),
    })
}

// Match the whole row on a fresh provider response. A successful lookup
// for a different episode, edition or file must never replace a stale offer.
fn matched<'a>(choice: &Selected<'_>, row: &'a serde_json::Value) -> Result<&'a str, Failure> {
    if choice.cursor.is_some() || choice.kind != Kind::Series {
        return Err(Failure::Unsupported);
    }
    let (prefix, file) = choice
        .payload
        .rsplit_once('.')
        .ok_or(Failure::InvalidResponse)?;
    let (id, edition) = prefix.rsplit_once('.').ok_or(Failure::InvalidResponse)?;
    let requested = Selection::payload(choice.kind, id, Some(edition))?;
    let candidate = Selection::target(
        Kind::Series,
        row["id"].as_str().ok_or(Failure::InvalidResponse)?,
        row["cut"].as_str(),
    )?;
    let actual = row["file"].as_str().ok_or(Failure::InvalidResponse)?;
    if !requested.matches(&candidate) || file != actual {
        return Err(Failure::Stale);
    }
    Ok(actual)
}

fn direct_response(choice: &Selected<'_>, links: &mut Links) -> Result<serde_json::Value, Failure> {
    let row = embedded::assignment(DIRECT, "window.player")?;
    matched(choice, &row)?;
    for video in row["videos"].as_array().ok_or(Failure::InvalidResponse)? {
        let height = video["height"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(Failure::InvalidResponse)?;
        let src = video["src"].as_str().ok_or(Failure::InvalidResponse)?;
        let mut track = Track::file(
            &format!("v{height}"),
            "video",
            &format!("{height}p"),
            src.into(),
        );
        track.width = video["width"].as_u64().and_then(|n| u32::try_from(n).ok());
        track.height = Some(height);
        track.edition = Some("sub".into());
        links.add(track)?;
    }
    let captions = row["en"].as_str().ok_or(Failure::InvalidResponse)?;
    links.add(subtitle("captions", "en", "vtt", captions.into()))?;
    Ok(row)
}

// One fresh provider response carries both direct renditions and several
// separately selectable mirror IDs for that very same episode and cut.
fn mixed<'a>(request: &'a Request, choice: &Selected<'_>) -> Result<factory::Choices<'a>, Failure> {
    let mut result = factory::Choices::new(request, choice)?;
    let mut links = Links::default();
    let row = direct_response(choice, &mut links)?;
    result.links("sub", links)?;
    for mirror in row["mirrors"].as_array().ok_or(Failure::InvalidResponse)? {
        let (key, label, host) = match mirror["server"].as_str() {
            Some("east") => ("east", "East", "east.example"),
            Some("west") => ("west", "West", "west.example"),
            _ => continue,
        };
        let file = mirror["file"].as_str().ok_or(Failure::InvalidResponse)?;
        result.extractor(
            "sub",
            Extractor::Host(host),
            key,
            label,
            file,
            mirror["expiry"].as_u64(),
        )?;
    }
    Ok(result)
}

impl Cloudstream for Demo {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.example.demo".into(),
            name: "Demo".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![BASE.into()],
            supports_latest: false,
            description: String::new(),
        }
    }

    fn server_switches(&self) -> &'static [factory::ServerSwitch] {
        &[factory::ServerSwitch {
            provider: "mirror",
            label: "Hide mirror",
        }]
    }

    fn capabilities(&self) -> Vec<Capability> {
        let mut features = factory::capabilities();
        features.push(factory::EXTRACTOR_ROUTING.optional());
        features.push(factory::EXTRACTOR_CHOICES.optional());
        features.push(factory::PLAYBACK_SWITCHES.optional());
        features
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: "Popular".into(),
        }]
    }

    fn home(&self, _: &str, page: u32, _: &[FilterValue]) -> Result<BookPage, Failure> {
        books(page, None)
    }

    fn search(&self, query: &str, page: u32, _: &[FilterValue]) -> Result<BookPage, Failure> {
        books(page, Some(query))
    }

    fn details(&self, url: &str) -> Result<BookDetails, Failure> {
        let key = url
            .strip_prefix("https://catalog.example/")
            .ok_or(Failure::Permission)?;
        Ok(BookDetails {
            key: url.into(),
            title: title(key)?.into(),
            author: None,
            description: None,
            cover_url: None,
            status: None,
            genres: vec![],
        })
    }

    fn work(&self, key: &str) -> Result<Work, Failure> {
        let id = key.strip_prefix("series/").ok_or(Failure::Permission)?;
        factory::catalog_work(
            key,
            title(key)?,
            Kind::Series,
            &Ids::one(Namespace::Imdb, id)?,
        )
    }

    fn episodes(&self, request: &Request) -> Result<Page, Failure> {
        let work = self.work(&request.work_key)?;
        if request.cursor.is_some() {
            return Err(Failure::Stale);
        }
        if work.key != SERIES {
            return Err(Failure::Unavailable);
        }
        let mut index = Index::from_work(work)?;
        let servers = [
            Server {
                provider: "direct",
                label: "Direct",
                origin: "https://video.example",
                payload: "tt0000011.2.3.sub.v3",
            },
            Server {
                provider: "mirror",
                label: "Mirror",
                origin: "https://mirror.example",
                payload: "tt0000011.2.3.sub.e3",
            },
        ];
        let eligible = if factory::EXTRACTOR_ROUTING.supported() {
            2
        } else {
            1
        };
        index.push(
            "ep23",
            "Third",
            Episode::Season {
                season: 2,
                episode: 3,
            },
            &servers[..eligible],
        )?;
        index.finish(None)
    }

    fn resolve_selected(&self, request: &Request, choice: &Selected<'_>) -> Result<Page, Failure> {
        match choice.provider {
            "direct" if factory::mixed_supported() => mixed(request, choice)?.finish("Direct"),
            "direct" => factory::collect(request, choice, "Direct", |links| {
                self.load_links(choice, links)
            }),
            "mirror" if factory::EXTRACTOR_ROUTING.supported() => {
                let row = embedded::json(EMBED)?;
                let file = matched(choice, &row)?;
                if row["host"] != "embed.example" {
                    return Err(Failure::Permission);
                }
                factory::handoff(
                    request,
                    choice,
                    Extractor::Host("embed.example"),
                    "mirror",
                    "Mirror",
                    file,
                )
            }
            _ => Err(Failure::Unsupported),
        }
    }

    fn load_links(
        &self,
        choice: &Selected<'_>,
        links: &mut Links,
    ) -> Result<Option<String>, Failure> {
        if choice.provider != "direct" {
            return Err(Failure::Permission);
        }
        direct_response(choice, links)?;
        Ok(None)
    }
}

#[test]
fn factory_preserves_catalog_and_selected_link_identity() {
    let guest = Factory(Demo);
    let first = guest.get_book_list("popular", 1, &[]).unwrap();
    let url = &first.books[0].key;
    assert_eq!(guest.get_book_details(url).unwrap().title, "First");
    assert!(
        guest
            .get_book_details("https://catalog.example.bad/series/tt0000011")
            .is_err()
    );
    assert_eq!(guest.search("Second", 1, &[]).unwrap().books.len(), 1);
    let mut query = Query {
        section: "popular".into(),
        ..Query::default()
    };
    let page = guest.0.discover(&query).unwrap();
    assert_eq!(page.items[0].key, SERIES);
    query.cursor = page.next_cursor;
    assert_eq!(guest.0.discover(&query).unwrap().items[0].title, "Second");
    query.section = "search".into();
    query.query = Some("First".into());
    assert!(matches!(guest.0.discover(&query), Err(Failure::Stale)));
    query.cursor = None;
    assert_eq!(guest.0.discover(&query).unwrap().items[0].key, SERIES);

    let request = Request {
        work_key: SERIES.into(),
        ..Request::default()
    };
    let work = guest.content(&request).unwrap().work;
    assert!(work.parts.is_empty());
    assert_eq!(work.external_ids["imdb"], "tt0000011");
    let index = guest.resolve(&request).unwrap().work;
    assert_eq!(index.parts[0].collection_key.as_deref(), Some("season.2"));
    let offer = &index.parts[0].segments[0].tracks[0];
    assert!(offer.url.is_none());
    let link = Request {
        work_key: offer.deferred_key.clone().unwrap(),
        ..Request::default()
    };
    assert!(parse(&link, Some("mirror")).is_err());
    assert!(parse(&link, None).is_err());
    let selected = parse(&link, Some("direct")).unwrap();
    let combined = mixed(&link, &selected).unwrap();
    assert!(matches!(
        combined.finish("Direct"),
        Err(Failure::Unsupported)
    ));
    let resolved = guest.0.resolve_selected(&link, &selected).unwrap();
    assert_eq!(resolved.work.key, link.work_key);
    let tracks = &resolved.work.parts[0].segments[0].tracks;
    assert_eq!(tracks.len(), 3);
    assert_eq!(tracks[0].height, Some(720));
    assert_eq!(tracks[1].height, Some(1080));
    assert_eq!(tracks[2].language.as_deref(), Some("en"));
    assert!(
        tracks
            .iter()
            .all(|t| t.deferred_key.is_none() && !t.cast && !t.download)
    );
}

#[test]
fn reject_wrong_file_cut_episode_and_service_handle() {
    let row = embedded::assignment(DIRECT, "window.player").unwrap();
    for payload in [
        "tt0000011.2.4.sub.v3",
        "tt0000011.2.3.dub.v3",
        "tt0000011.2.3.sub.v4",
    ] {
        let request = Request {
            work_key: format!("links.v1.builtin.direct.series.{payload}"),
            ..Request::default()
        };
        let choice = parse(&request, Some("direct")).unwrap();
        assert_eq!(matched(&choice, &row), Err(Failure::Stale));
    }
    let request = Request {
        work_key: "links.v1.svc.direct.series.tt0000011.2.3".into(),
        ..Request::default()
    };
    assert!(parse(&request, Some("direct")).is_err());
}

#[test]
fn handoff_is_one_opaque_reference_and_no_rights() {
    let mut request = Request {
        work_key: "links.v1.builtin.mirror.series.tt0000011.2.3.sub.e3".into(),
        ..Request::default()
    };
    let choice = parse(&request, Some("mirror")).unwrap();
    let row = embedded::json(EMBED).unwrap();
    let file = matched(&choice, &row).unwrap();
    let host = Extractor::Host("embed.example");
    // There is no negotiated host in this synthetic native case.
    assert!(matches!(
        factory::handoff(&request, &choice, host, "mirror", "Mirror", file),
        Err(Failure::Unsupported)
    ));
    for (extractor, reference) in [
        (host, "extract/host/embed.example/e3"),
        (
            Extractor::Installed("org.example.embed"),
            "extract/org.example.embed/e3",
        ),
    ] {
        let page =
            handoff_page(&request, choice.kind, extractor, "mirror", "Mirror", file).unwrap();
        assert_eq!(page.work.key, request.work_key);
        assert_eq!(page.work.kind, "series");
        assert!(page.next_cursor.is_none());
        assert_eq!(page.work.parts.len(), 1);
        let part = &page.work.parts[0];
        assert_eq!(part.key, "selection");
        assert_eq!(part.segments.len(), 1);
        let segment = &part.segments[0];
        assert_eq!(segment.key, "handoff");
        assert_eq!(segment.tracks.len(), 1);
        let track = &segment.tracks[0];
        assert_eq!(track.deferred_key.as_deref(), Some(reference));
        assert!(track.url.is_none() && !track.cast && !track.download && !track.seekable);
    }
    assert!(
        Extractor::Host("https://embed.example")
            .reference(file)
            .is_err()
    );
    assert!(Extractor::Host("127.0.0.1").reference(file).is_err());
    assert!(host.reference("https://video.example/asset").is_err());
    assert!(host.reference(&"a".repeat(246)).is_err());
    request.cursor = Some("page2".into());
    assert!(handoff_page(&request, Kind::Series, host, "mirror", "Mirror", file).is_err());
}

#[test]
fn exact_match_requires_one_shared_consistent_id_and_release() {
    let mut wanted = Selection::target(Kind::Series, "tt0000011:2:3", Some("sub")).unwrap();
    wanted.ids.insert(Namespace::Tmdb, "12").unwrap();
    let mut candidate = Selection::payload(Kind::Series, "tmdb.12.2.3", Some("sub")).unwrap();
    assert!(wanted.matches(&candidate));
    assert!(
        wanted
            .unique(&[candidate.clone(), candidate.clone()], |row| row)
            .is_err()
    );
    candidate.ids.insert(Namespace::Imdb, "tt0000012").unwrap();
    assert!(!wanted.matches(&candidate));
    assert!(Selection::target(Kind::Movie, "tt0000011:2:3", None).is_err());
    assert!(Selection::target(Kind::Series, "tt0000011", None).is_err());
    assert!(Selection::target(Kind::Series, "tt0000011:1:2:3", None).is_err());
    assert!(Selection::target(Kind::Anime, "kitsu:12", None).is_err());
    let anime = Selection::target(Kind::Anime, "kitsu:12:3", Some("sub")).unwrap();
    let mut other = Selection::target(Kind::Anime, "anilist:12:3", Some("sub")).unwrap();
    assert!(!anime.matches(&other));
    other.ids.insert(Namespace::Kitsu, "12").unwrap();
    assert!(anime.matches(&other));
    other.episode = Episode::Season {
        season: 1,
        episode: 3,
    };
    assert!(!anime.matches(&other));
    assert!(Episode::from_parts(Kind::Anime, None, None).is_err());
}

#[test]
fn bounded_literals_reject_ambiguous_or_executable_values() {
    for input in [
        "const player = {src: choose()}",
        "player = {src: 'first', src: 'second'};",
        "player = {src: 'first'}; run()",
        "player = {src: variable}",
        "other = {src: 'first'};",
        "player = {__proto__: {}}",
    ] {
        assert!(embedded::assignment(input, "player").is_err());
    }
    assert!(embedded::literal(&format!("[{}]", "0,".repeat(8200))).is_err());
    assert!(embedded::literal(&format!("['{}']", "a".repeat(256 * 1024))).is_err());
    assert!(embedded::json(&format!("{}0{}", "[".repeat(40), "]".repeat(40))).is_err());
    assert_eq!(
        embedded::literal("{data: ['a', true, null,],}").unwrap()["data"][0],
        "a"
    );
}

#[test]
fn stepped_lookup_requires_explicit_provider_opt_in() {
    let request = Request {
        work_key: "links.v1.builtin.mirror.steps.anime.many.kitsu.21.3".into(),
        ..Request::default()
    };
    assert!(matches!(
        parse(&request, Some("mirror")),
        Err(Failure::Unsupported)
    ));
    let selection = super::parse_handle(&request, Some("mirror")).unwrap();
    assert_eq!(selection.kind, Kind::Anime);
    assert_eq!(selection.payload, "many.kitsu.21.3");
    assert!(selection.stepped);
    assert!(super::parse_handle(&request, Some("other")).is_err());
}
