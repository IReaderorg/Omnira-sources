// SPDX-License-Identifier: GPL-3.0-or-later
//! Four separate operators with the same German XCine API shape.
use europe_video::{Fail, Result, decode, get, https, identifier, text};
use omnira_cloud_video::renditions;
use omnira_regional_video::routing;
use omnira_source_sdk::{
    capabilities::Feature,
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::{Variant, Variants, media::Edition, playback::Links},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use video_listings::{Catalog, Entries, Episode, ListingDetails, Listings, Resolver, Selection};

struct Package;
omnira_source_sdk::export_source!(Package, dispatch_variants);

impl Variants for Package {
    fn variants() -> Vec<Variant> {
        vec![
            Variant::extended::<Listings<XCineRu>>(),
            Variant::extended::<Listings<Movie4k>>(),
            Variant::extended::<Listings<StreamCloud>>(),
            Variant::extended::<Listings<KinoKiste>>(),
        ]
    }
}

macro_rules! operator {
    ($ty:ident, $key:literal, $name:literal, $origin:literal) => {
        struct $ty;

        impl Catalog for $ty {
            const VERSION: u32 = 5;
            const ID: &'static str = concat!("org.omnira.de.", $key);
            const NAME: &'static str = $name;
            const LANGUAGE: &'static str = "de";
            const DESCRIPTION: &'static str =
                "Filme und Serien nach Genre und Beliebtheit mit separat wählbaren Wiedergabequellen.";
            const ORIGINS: &'static [&'static str] = &[$origin];
            const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = BROWSE;
            const ROUTE_EXTRACTORS: bool = true;
            const PLAYBACK_FEATURES: &'static [Feature] = &[routing::CHOICES];
            const RESOLVERS: &'static [Resolver] = &[Resolver {
                key: $key,
                label: $name,
                origin: $origin,
                exchange: None,
                supports: |s| coordinate(s).is_ok(),
                load: |s, links| playback($origin, s, links),
            }];

            fn resolve_selected(req: &Request, site: &Resolver, item: Selection<'_>) -> Result<Page> {
                item.require_selection(req, site, false)?;
                if site.key != $key || site.origin != $origin {
                    return Err(Fail::Permission);
                }
                let (rows, until) = selected_rows($origin, item, routing::ROUTING.supported())?;
                german_players::selected(req, edition(item.episode), Self::NAME, rows, until)
            }

            fn browse(section: &str, page: u32) -> Result<BookPage> {
                let (kind, rest) = section.split_once(',').ok_or(Fail::Unsupported)?;
                let (order, genre) = rest.split_once(',').ok_or(Fail::Unsupported)?;
                let suffix = format!("type={kind}&order_by={order}&genre={}&page={page}",
                    encode_query_component(genre));
                list($origin, &suffix, page, false)
            }

            fn search(query: &str, page: u32) -> Result<BookPage> {
                let suffix = format!(
                    "keyword={}&year=&networks=&rating=&votes=&genre=&country=&cast=&directors=&type=&order_by=&page={page}&limit=20",
                    encode_query_component(query)
                );
                list($origin, &suffix, page, true)
            }

            fn validate(path: &str) -> Result<()> {
                article(path).map(|_| ())
            }

            fn load(path: &str) -> Result<ListingDetails> {
                let value = watch($origin, path)?;
                listing($origin, &value)
            }
        }
    };
}

operator!(XCineRu, "xcineru", "XcineRU", "https://xcine.ru");
operator!(Movie4k, "movie4k", "Movie4k", "https://movie4k.sx");
operator!(
    StreamCloud,
    "streamcloud",
    "Streamcloud",
    "https://streamcloud.sx"
);
operator!(
    KinoKiste,
    "kinokiste",
    "KinoKiste",
    "https://kinokiste.club"
);

const BROWSE: &[(&str, &str, &str)] = &[
    ("popular", "Film-Trends", "movies,trending,"),
    ("tv", "Serien-Trends", "tvseries,trending,"),
    ("latest", "Neue Filme", "movies,updates,"),
    ("tv-new", "Neue Serien", "tvseries,updates,"),
    ("most", "Meistgesehene Filme", "movies,views,"),
    ("tv-most", "Meistgesehene Serien", "tvseries,views,"),
    ("action", "Action-Trends", ",trending,Action"),
    ("action-new", "Neu in Action", ",updates,Action"),
    ("action-most", "Meistgesehen in Action", ",views,Action"),
    ("animation", "Animation-Trends", ",trending,Animation"),
    ("animation-new", "Neu in Animation", ",updates,Animation"),
    (
        "animation-most",
        "Meistgesehen in Animation",
        ",views,Animation",
    ),
    ("comedy", "Komödie-Trends", ",trending,Komödie"),
    ("comedy-new", "Neu in Komödie", ",updates,Komödie"),
    ("comedy-most", "Meistgesehen in Komödie", ",views,Komödie"),
    (
        "documentary",
        "Dokumentation-Trends",
        ",trending,Dokumentation",
    ),
    (
        "documentary-new",
        "Neu in Dokumentation",
        ",updates,Dokumentation",
    ),
    (
        "documentary-most",
        "Meistgesehen in Dokumentation",
        ",views,Dokumentation",
    ),
    ("drama", "Drama-Trends", ",trending,Drama"),
    ("drama-new", "Neu in Drama", ",updates,Drama"),
    ("drama-most", "Meistgesehen in Drama", ",views,Drama"),
    ("family", "Familie-Trends", ",trending,Familie"),
    ("family-new", "Neu in Familie", ",updates,Familie"),
    ("family-most", "Meistgesehen in Familie", ",views,Familie"),
    ("horror", "Horror-Trends", ",trending,Horror"),
    ("horror-new", "Neu in Horror", ",updates,Horror"),
    ("horror-most", "Meistgesehen in Horror", ",views,Horror"),
    ("romance", "Romantik-Trends", ",trending,Romantik"),
    ("romance-new", "Neu in Romantik", ",updates,Romantik"),
    (
        "romance-most",
        "Meistgesehen in Romantik",
        ",views,Romantik",
    ),
    ("scifi", "Sci-Fi-Trends", ",trending,Sci-Fi"),
    ("scifi-new", "Neu in Sci-Fi", ",updates,Sci-Fi"),
    ("scifi-most", "Meistgesehen in Sci-Fi", ",views,Sci-Fi"),
    ("thriller", "Thriller-Trends", ",trending,Thriller"),
    ("thriller-new", "Neu in Thriller", ",updates,Thriller"),
    (
        "thriller-most",
        "Meistgesehen in Thriller",
        ",views,Thriller",
    ),
];

fn article(path: &str) -> Result<&str> {
    path.strip_prefix("watch/")
        .filter(|id| valid(id))
        .ok_or(Fail::Permission)
}

fn valid(id: &str) -> bool {
    id.len() <= 96 && !id.contains('.') && identifier(id)
}

fn public(row: &Value) -> bool {
    ![
        "adult",
        "isAdult",
        "premium",
        "locked",
        "requiresLogin",
        "blocked",
        "expired",
        "private",
        "protected",
        "requiresAuth",
        "requiresSubscription",
        "geoBlocked",
        "paid",
        "isDrm",
        "isEncrypted",
        "cookie",
        "requestHeaders",
        "referrer",
        "authorization",
    ]
    .iter()
    .any(|name| !row[*name].is_null() && row[*name] != false && row[*name] != 0)
        && !matches!(
            row["rating"].as_str(),
            Some("18" | "FSK 18" | "FSK18" | "X" | "XXX")
        )
}

fn poster(value: &str) -> Option<String> {
    let raw = value
        .strip_prefix("/")
        .or_else(|| value.strip_prefix("https://image.tmdb.org/t/p/w500/"))?;
    (identifier(raw) && raw.ends_with(".jpg"))
        .then(|| format!("https://image.tmdb.org/t/p/w500/{raw}"))
}

fn item(origin: &str, raw: &Value) -> Option<BookItem> {
    let id = raw["_id"].as_str().filter(|s| valid(s))?;
    let title = ["title", "original_title"]
        .iter()
        .find_map(|p| text(raw[*p].as_str()?, 300))?;
    if !public(raw) || title.contains("://") {
        return None;
    }
    Some(BookItem {
        key: format!("{origin}/watch/{id}"),
        title: title.to_owned(),
        cover_url: ["poster_season_path", "poster_path", "backdrop_path"]
            .iter()
            .find_map(|p| poster(raw[*p].as_str()?)),
        author: None,
    })
}

fn list(origin: &str, suffix: &str, page: u32, search: bool) -> Result<BookPage> {
    let payload: Value = decode(&get(&format!("{origin}/data/browse/?lang=2&{suffix}"))?)?;
    if !public(&payload) {
        return Err(Fail::Unavailable);
    }
    if payload
        .get("page")
        .is_some_and(|v| v.as_u64() != Some(u64::from(page)))
    {
        return Err(Fail::Stale);
    }
    let rows = payload["movies"]
        .as_array()
        .filter(|a| a.len() <= 256)
        .ok_or(Fail::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books = rows
        .iter()
        .filter_map(|r| item(origin, r))
        .filter(|item| seen.insert(item.key.clone()))
        .collect();
    Ok(BookPage {
        books,
        has_next_page: page < 1000
            && !rows.is_empty()
            && payload["totalPages"]
                .as_u64()
                .map_or(!search, |pages| u64::from(page) < pages),
    })
}

fn watch(origin: &str, path: &str) -> Result<Value> {
    let id = article(path)?;
    let raw: Value = decode(&get(&format!("{origin}/data/watch/?_id={id}"))?)?;
    if raw["_id"].as_str() != Some(id) {
        return Err(Fail::Stale);
    }
    if !public(&raw) || !renditions::direct(&raw) {
        return Err(Fail::Unavailable);
    }
    Ok(raw)
}

fn series(raw: &Value) -> Result<bool> {
    match raw["tv"].as_u64() {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        _ => Err(Fail::InvalidResponse),
    }
}

fn streams(raw: &Value) -> Result<&[Value]> {
    raw["streams"]
        .as_array()
        .filter(|rows| rows.len() <= 4096)
        .map(Vec::as_slice)
        .ok_or(Fail::Unavailable)
}

fn edition(episode: bool) -> Edition<'static> {
    if episode {
        Edition::series()
    } else {
        Edition::movie()
    }
}

fn usable(row: &Value, episode: bool, allow: bool) -> Option<&str> {
    let tag = row["_id"].as_str()?;
    if !valid(tag) || tag.len() > 48 || !public(row) || !renditions::direct(row) {
        return None;
    }
    german_players::expiry(row)?;
    let url = https(row["stream"].as_str()?)?;
    let origin = renditions::candidate(url)?;
    if german_players::is_player(url) {
        return german_players::supported(url, edition(episode), allow).then_some(url);
    }
    // Apply the same MIME, path and role checks before filling the five
    // slots as when emitting a rendition. A candidate is never a grant.
    let mut file = row.clone();
    file["url"] = url.into();
    renditions::offered(std::slice::from_ref(&file), &[origin]).then_some(url)
}

fn number(row: &Value) -> Option<u32> {
    u32::try_from(row["e"].as_u64()?).ok()?.checked_add(1)
}

fn listing(origin: &str, raw: &Value) -> Result<ListingDetails> {
    let card = item(origin, raw).ok_or(Fail::Unavailable)?;
    let rows = streams(raw)?;
    let routing = routing::ROUTING.supported();
    let entries = if series(raw)? {
        let mut episodes = BTreeMap::new();
        for stream in rows.iter().filter(|r| usable(r, true, routing).is_some()) {
            let Some(n) = number(stream) else { continue };
            episodes.entry(n).or_insert_with(|| Episode {
                id: format!("episode-{n}"),
                name: stream["e_title"]
                    .as_str()
                    .and_then(|v| text(v, 256))
                    .filter(|s| !s.contains("://"))
                    .map_or_else(|| format!("Folge {n}"), str::to_owned),
                number: Some(n),
                season: None,
            });
        }
        if episodes.is_empty() {
            return Err(Fail::Unavailable);
        }
        Entries::Series(episodes.into_values().collect())
    } else if rows
        .iter()
        .any(|r| matches_part(r, None) && usable(r, false, routing).is_some())
    {
        Entries::Film("film".into())
    } else {
        return Err(Fail::Unavailable);
    };
    Ok(ListingDetails {
        details: BookDetails {
            key: card.key,
            title: card.title,
            cover_url: card.cover_url,
            author: None,
            description: ["storyline", "overview"]
                .iter()
                .find_map(|p| text(raw[*p].as_str()?, 16_384))
                .map(str::to_owned),
            genres: raw["genres"]
                .as_str()
                .unwrap_or_default()
                .split(',')
                .filter_map(|g| text(g, 96))
                .take(32)
                .map(str::to_owned)
                .collect(),
            status: None,
        },
        entries,
    })
}

fn coordinate(s: Selection<'_>) -> Result<Option<u32>> {
    article(s.work_key)?;
    if !s.episode && s.part_key == "film" {
        return Ok(None);
    }
    if s.episode
        && let Some(raw) = s.part_key.strip_prefix("episode-")
        && let Ok(n) = raw.parse::<u32>()
        && n > 0
        && raw == n.to_string()
    {
        return Ok(Some(n));
    }
    Err(Fail::Permission)
}

fn matches_part(row: &Value, n: Option<u32>) -> bool {
    match n {
        Some(expected) => number(row) == Some(expected),
        None => row["e"].is_null() || row["e"] == 0,
    }
}

fn selected_rows(origin: &str, s: Selection<'_>, allow: bool) -> Result<(Vec<Value>, Option<u64>)> {
    let n = coordinate(s)?;
    let raw = watch(origin, s.work_key)?;
    if series(&raw)? != s.episode {
        return Err(Fail::Stale);
    }
    let until = german_players::expiry(&raw).ok_or(Fail::InvalidResponse)?;
    Ok((candidates(streams(&raw)?, n, allow)?, until))
}

// Direct-only compatibility callback for Catalog callers outside resolve_selected.
fn playback(origin: &str, s: Selection<'_>, links: &mut Links) -> Result<()> {
    let (mut streams, until) = selected_rows(origin, s, false)?;
    if let Some(limit) = until {
        for row in &mut streams {
            let end = german_players::expiry(row)
                .ok_or(Fail::InvalidResponse)?
                .unwrap_or(limit);
            row["expiresAt"] = end.min(limit).into();
        }
    }
    renditions::proposals(&streams, &[], links)
}

fn candidates(rows: &[Value], n: Option<u32>, allow: bool) -> Result<Vec<Value>> {
    let mut groups: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let mut parts = BTreeSet::new();
    let mut matching = false;
    for row in rows.iter().filter(|r| matches_part(r, n)) {
        matching = true;
        let Some(url) = usable(row, n.is_some(), allow) else {
            continue;
        };
        let id = row["_id"].as_str().ok_or(Fail::InvalidResponse)?;
        if !parts.insert(id) {
            return Err(Fail::Stale);
        }
        let host = renditions::candidate(url).ok_or(Fail::Permission)?;
        let added = row["added"]
            .as_str()
            .and_then(|s| text(s, 64))
            .unwrap_or_default();
        groups.entry(host).or_default().push((added, id, url, row));
    }
    if !matching {
        return Err(Fail::Stale);
    }
    if rows.iter().any(|row| {
        !matches_part(row, n) && row["_id"].as_str().is_some_and(|id| parts.contains(id))
    }) {
        return Err(Fail::Stale);
    }
    let mut result = vec![];
    let mut direct = 0;
    let mut deferred = 0;
    let mut seen = BTreeSet::new();
    for group in groups.values_mut() {
        group.sort_by(|a, b| b.0.cmp(a.0).then(a.1.cmp(b.1)));
        for &(_, id, url, raw) in group.iter().filter(|entry| seen.insert(entry.2)).take(5) {
            if german_players::is_player(url) {
                if deferred >= 16 {
                    continue;
                }
                deferred += 1;
            } else {
                if direct >= 32 {
                    continue;
                }
                direct += 1;
            }
            let mut row = raw.clone();
            row["url"] = url.into();
            row["id"] = id.into();
            result.push(row);
            if direct == 32 && deferred == 16 {
                return Ok(result);
            }
        }
    }
    if result.is_empty() {
        return Err(Fail::Unavailable);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn restrict_to_selected_episode_and_newest_five_per_host() {
        let mut rows: Vec<_> = (1..=7)
            .map(|n| {
                json!({
                    "_id":n.to_string(), "e":0, "added":n.to_string(),
                    "stream":format!("https://cdn.example.org/{n}.mp4")
                })
            })
            .collect();
        rows.push(json!({"_id":"other","e":0,"stream":"https://stream.example.org/one.m3u8"}));
        rows.push(json!({"_id":"two","e":1,"stream":"https://stream.example.org/two.m3u8"}));
        rows.push(
            json!({"_id":"locked","e":0,"drm":true,"stream":"https://cdn.example.org/e.mp4"}),
        );
        let sources =
            candidates(&rows, Some(1), true).expect("collect eligible streams for episode one");
        let ids: Vec<_> = sources
            .iter()
            .map(|v| {
                v["id"]
                    .as_str()
                    .expect("read the stream identifier for the per-host ordering check")
            })
            .collect();
        assert_eq!(ids, ["7", "6", "5", "4", "3", "other"]);
        assert_eq!(
            candidates(&rows, Some(2), true).expect("select the episode two stream")[0]["id"],
            "two"
        );
        assert!(matches!(candidates(&rows, Some(3), true), Err(Fail::Stale)));
    }

    #[test]
    fn duplicate_urls_and_bad_mime_do_not_displace_other_choices() {
        let mut rows: Vec<_> = (1..=6)
            .map(|id| json!({"_id":id.to_string(), "added":"8", "stream":"https://cdn.test/a.mp4"}))
            .collect();
        rows.extend([
            json!({"_id":"a","added":"7","stream":"https://cdn.test/b.mp4","type":"text/html"}),
            json!({"_id":"b","added":"6","stream":"https://cdn.test/embed/film","format":"hls"}),
            json!({"_id":"c","added":"5","stream":"https://cdn.test/video","format":"hls"}),
            json!({"_id":"d","added":"4","stream":"https://cdn.test/clear.mp4"}),
        ]);
        let files = candidates(&rows, None, true).expect("retain valid independent choices");
        assert_eq!(files.len(), 3);
        assert_eq!(files[1]["id"], "c");
        assert_eq!(files[2]["id"], "d");
    }

    #[test]
    fn no_implicit_embedding_or_ambiguous_replacement() {
        let mut rows = vec![json!({"_id":"a","stream":"https://example.org/embed/film"})];
        assert!(matches!(
            candidates(&rows, None, true),
            Err(Fail::Unavailable)
        ));
        rows[0]["stream"] = "https://example.org/a.mp4".into();
        rows.push(json!({"_id":"a","stream":"https://example.org/b.mp4"}));
        assert!(matches!(candidates(&rows, None, true), Err(Fail::Stale)));
    }

    #[test]
    fn delegated_rows_follow_the_selected_part_and_the_same_five_per_host_bound() {
        let mut rows: Vec<_> = (1..=7)
            .map(|n| {
                json!({
                    "_id":format!("v{n}"), "e":0, "added":n.to_string(),
                    "stream":format!("https://vidoza.net/embed-Example{n}.html")
                })
            })
            .collect();
        rows.push(json!({"_id":"x","e":1,"stream":"https://sendvid.com/embed/Other03"}));
        rows.push(json!({"_id":"public","e":0,"stream":"https://cdn.example.org/media.mp4"}));
        rows.push(json!({"_id":"p","e":0,"requiresLogin":true,"stream":"https://vidoza.net/embed-Private7.html"}));
        rows.push(json!({"_id":"bad","e":0,"expiresAt":0,"stream":"https://vidoza.net/embed-BadExpiry7.html"}));
        let available = candidates(&rows, Some(1), true)
            .expect("collect direct and delegated sources for episode one");
        assert_eq!(
            available
                .iter()
                .map(|r| r["id"]
                    .as_str()
                    .expect("read the identifier of each selected source"))
                .collect::<Vec<_>>(),
            ["public", "v7", "v6", "v5", "v4", "v3"]
        );
        assert_eq!(
            candidates(&rows, Some(1), false)
                .expect("retain the public stream without extractor routing")
                .len(),
            1
        );
        assert_eq!(
            candidates(&rows, Some(2), true).expect("select the delegated source for episode two")
                [0]["id"],
            "x"
        );
        assert!(matches!(
            candidates(&rows, Some(2), false),
            Err(Fail::Unavailable)
        ));
        rows.push(json!({"_id":"x","e":0,"stream":"https://vidoza.net/embed-WrongKey.html"}));
        assert!(matches!(candidates(&rows, Some(2), true), Err(Fail::Stale)));
    }

    #[test]
    fn coordinates_must_be_canonical() {
        for part_key in ["episode-1.1", "episode-0", "episode-01", "film"] {
            assert!(
                coordinate(Selection {
                    work_key: "watch/show",
                    part_key,
                    episode: true
                })
                .is_err()
            );
        }
        assert!(article("watch/one?other=1").is_err());
    }
}
