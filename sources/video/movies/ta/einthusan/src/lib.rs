// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
pub mod direct;
use omnira_cloud_video::renditions;

omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const ID: &str = "org.omnira.ta.einthusan";
const PROVIDER: &str = "einthusan";
const NAME: &str = "Einthusan";
const LANG: &str = "ta";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://einthusan.tv"];
const DESCRIPTION: &str = "Browse eight regional catalogs. Search two languages per page or choose a language. Public HTTPS playback only, where authorized.";

use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::utilities::html_rows,
    protocol::*,
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;
const LINKS: Option<catalog::Links> = Some(resolve);
const SECTIONS: &[(&str, &str)] = &[
    ("tamil", "Tamil Movies"),
    ("hindi", "Hindi Movies"),
    ("telugu", "Telugu Movies"),
    ("malayalam", "Malayalam Movies"),
    ("kannada", "Kannada Movies"),
    ("bengali", "Bengali Movies"),
    ("marathi", "Marathi Movies"),
    ("punjabi", "Punjabi Movies"),
];
const SUMMARY: &str = "#UIMovieSummary > ul > li";
fn kind(_: &str) -> &'static str {
    "movie"
}
fn language(s: &str) -> bool {
    SECTIONS.iter().any(|&(id, _)| s == id)
}

// Keep the public language selector and trailing slash in the work
// identity. The app intentionally discards queries from media keys.
fn work(href: &str) -> Option<String> {
    let relative = href.strip_prefix(ORIGINS[0]).unwrap_or(href);
    let (path, lang) = match relative.split_once('?') {
        Some((p, query)) => (p, query.strip_prefix("lang=").filter(|k| language(k))?),
        None => (relative, "default"),
    };
    let path = path.strip_prefix("/movie/")?;
    let (bare, slash) = path.strip_suffix('/').map_or((path, "n"), |s| (s, "s"));
    let (class, id) = bare.split_once('/')?;
    if class == "results" || !direct::slug(class, 24) || !direct::slug(id, 72) {
        return None;
    }
    Some(format!("film/{lang}/{slash}/{class}/{id}"))
}

fn url(key: &str) -> Result<String, Failure> {
    let pieces: Vec<_> = key.split('/').collect();
    let ["film", lang, flag, kind, id] = pieces.as_slice() else {
        return Err(Failure::InvalidResponse);
    };
    let end = match *flag {
        "s" => "/",
        "n" => "",
        _ => return Err(Failure::InvalidResponse),
    };
    let q = if *lang == "default" {
        String::new()
    } else {
        format!("?lang={lang}")
    };
    let link = format!("{}/movie/{kind}/{id}{end}{q}", ORIGINS[0]);
    if work(&link).as_deref() != Some(key) {
        return Err(Failure::InvalidResponse);
    }
    Ok(link)
}

fn identify(key: &str) -> Result<&str, Failure> {
    url(key).map(|_| key)
}

fn poster(raw: &str) -> Option<String> {
    if raw.starts_with("//") {
        direct::home_href(&format!("https:{raw}"))
    } else {
        direct::home_href(raw)
    }
}

fn cards(body: &str) -> Result<Vec<BookItem>, Failure> {
    let rows = html_rows(
        body,
        SUMMARY,
        &[
            ("div.block2 > a.title", "href"),
            ("div.block2 > a.title > h3", ""),
            ("div.block1 > a > img", "src"),
            ("div.block1 > a > img", "data-src"),
        ],
        256,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let [Some(link), Some(title), cover, lazy] = r.as_slice() else {
                return None;
            };
            let id = work(link)?;
            Some(BookItem {
                key: format!("{}/{id}", ORIGINS[0]),
                title: catalog::text(title)?.into(),
                author: None,
                cover_url: lazy
                    .as_deref()
                    .and_then(poster)
                    .or_else(|| cover.as_deref().and_then(poster)),
            })
        })
        .collect())
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    // The provider has one search per language. Do not issue eight requests
    // on each user keystroke or fan out to unselected languages in discovery.
    let (languages, more) = if section.is_empty() && search.is_some() {
        let start = page.saturating_sub(1) as usize * 2;
        let pair = SECTIONS.get(start..start + 2).ok_or(Failure::Unsupported)?;
        (vec![pair[0].0, pair[1].0], start + 2 < SECTIONS.len())
    } else if language(section) {
        (vec![section], false)
    } else {
        return Err(Failure::Unsupported);
    };
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    let mut next = false;
    for lang in languages {
        let suffix = match search {
            Some(q) => format!(
                "lang={lang}&query={}",
                encode_query_component(q).replace("%20", "+")
            ),
            None => format!("find=Recent&lang={lang}"),
        };
        let p = if !section.is_empty() && page > 1 {
            format!("&page={page}")
        } else {
            String::new()
        };
        let body = catalog::get(&format!("{}/movie/results/?{suffix}{p}", ORIGINS[0]))?;
        for book in cards(&body)? {
            if seen.insert(book.key.clone()) {
                books.push(book);
            }
        }
        if !section.is_empty() {
            let next_page = format!("page={}", page + 1);
            let nav = html_rows(&body, "a[href*='page=']", &[("", "href")], 256)
                .map_err(|_| Failure::InvalidResponse)?;
            next = nav.iter().any(|row| {
                row[0]
                    .as_deref()
                    .is_some_and(|h| h.split(['?', '&']).any(|term| term == next_page))
            });
        }
    }
    if books.is_empty() && search.is_none() && page == 1 {
        return Err(Failure::Unavailable);
    }
    Ok(BookPage {
        books,
        has_next_page: next || more,
    })
}

fn entry(id: &str) -> Result<(BookItem, String), Failure> {
    let body = catalog::get(&url(id)?)?;
    let key = format!("{}/{id}", ORIGINS[0]);
    let book = cards(&body)?
        .into_iter()
        .next()
        .filter(|b| b.key == key)
        .ok_or(Failure::Stale)?;
    Ok((book, body))
}

fn details(key: &str, id: &str) -> Result<BookDetails, Failure> {
    let (book, body) = entry(id)?;
    let rows =
        html_rows(&body, "p.synopsis", &[("", "")], 8).map_err(|_| Failure::InvalidResponse)?;
    Ok(BookDetails {
        key: key.into(),
        title: book.title,
        cover_url: book.cover_url,
        author: None,
        description: rows.first().and_then(|r| r[0].clone()),
        genres: vec![],
        status: None,
    })
}

fn media(fields: &[Option<String>]) -> Vec<Value> {
    let [mp4, hls, paid, drm, preview] = fields else {
        return vec![];
    };
    if [paid, drm, preview].into_iter().any(|f| {
        f.as_deref()
            .is_some_and(|s| !matches!(s, "0" | "false" | ""))
    }) {
        return vec![];
    }
    [mp4, hls]
        .into_iter()
        .filter_map(|candidate| {
            let raw = candidate.as_deref()?;
            let local;
            let link = if raw.starts_with('/') {
                local = direct::home_href(raw)?;
                local.as_str()
            } else {
                raw
            };
            let path = link.split('?').next()?;
            if !link.starts_with("https://") || !(path.ends_with(".m3u8") || path.ends_with(".mp4"))
            {
                return None;
            }
            direct::stream(link)
        })
        .collect()
}

const RESTRICTED: &str = concat!(
    "[hidden],[disabled],[aria-disabled=true],.locked,.premium,.preview,.trailer,",
    "[data-requires-login],[data-requires-auth],[data-locked],[data-encrypted],",
    "[data-protected],[data-headers],[data-cookie],[data-license],[data-referer],",
    "[data-premium]:not([data-premium=false]):not([data-premium='0']),",
    "[data-drm]:not([data-drm=false]):not([data-drm='0']),",
    "[data-preview]:not([data-preview=false]):not([data-preview='0'])"
);

fn player(id: &str) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    let (_, body) = entry(id)?;
    let rows = html_rows(
        &body,
        "#UIVideoPlayer",
        &[
            ("", "data-mp4-link"),
            ("", "data-hls-link"),
            ("", "data-premium"),
            ("", "data-drm"),
            ("", "data-preview"),
        ],
        2,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let [row] = rows.as_slice() else {
        return Err(Failure::Unavailable);
    };
    // A public-looking URL inside a gated container is not a playable option.
    for selector in [
        format!(":is({RESTRICTED}) #UIVideoPlayer"),
        format!("#UIVideoPlayer:is({RESTRICTED})"),
    ] {
        if !html_rows(&body, &selector, &[("", "id")], 1)
            .map_err(|_| Failure::InvalidResponse)?
            .is_empty()
        {
            return Err(Failure::Unavailable);
        }
    }
    let links = media(row);
    if links.is_empty() {
        return Err(Failure::Unavailable);
    }
    let mut denied = BTreeSet::new();
    for selector in [
        format!("#UIVideoPlayer :is({RESTRICTED}) track[src]"),
        format!("#UIVideoPlayer track[src]:is({RESTRICTED})"),
    ] {
        for row in
            html_rows(&body, &selector, &[("", "src")], 32).map_err(|_| Failure::InvalidResponse)?
        {
            if let Some(url) = row[0].as_deref().and_then(direct::home_href) {
                denied.insert(url);
            }
        }
    }
    let cues = html_rows(
        &body,
        "#UIVideoPlayer track[src][srclang]",
        &[("", "kind"), ("", "src"), ("", "srclang")],
        32,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let captions = cues
        .iter()
        .filter_map(|fields| {
            let [Some(kind), Some(raw), Some(lang)] = fields.as_slice() else {
                return None;
            };
            if !matches!(kind.as_str(), "subtitles" | "captions") {
                return None;
            }
            let url = direct::home_href(raw)?;
            if denied.contains(&url) || !(url.ends_with(".vtt") || url.ends_with(".srt")) {
                return None;
            }
            Some(serde_json::json!({"url":url,"language":lang}))
        })
        .collect();
    Ok((links, captions))
}

fn index(req: &Request, id: &str) -> Result<Page, Failure> {
    if req.cursor.is_some() {
        return Err(Failure::Stale);
    }
    player(id)?;
    direct::page(
        id,
        vec![direct::Item {
            key: "film".into(),
            label: "Movie".into(),
            season: 1,
            number: 1,
            handle: id.replace('/', "."),
        }],
        None,
        ORIGINS[0],
    )
}

fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "movie", |suffix, links| {
        let id = suffix.replace('.', "/");
        let (streams, captions) = player(identify(&id)?)?;
        direct::emit(&streams, &captions, links)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movie_identity_carries_only_exact_language_and_url_shape() {
        for path in [
            "/movie/watch/123",
            "/movie/watch/123/?lang=tamil",
            "/movie/watch/abc?lang=hindi",
        ] {
            assert_eq!(
                url(&work(path).unwrap()).unwrap(),
                format!("{}{path}", ORIGINS[0])
            );
        }
        for invalid in [
            "//foreign.example.test/movie/watch/2",
            "/movie/watch/../",
            "/movie/watch/2?lang=hidden",
            "/movie/watch/2?lang=tamil&lang=hindi",
            "/movie/results/?find=Recent",
            "/movie/watch/2#test",
        ] {
            assert!(work(invalid).is_none());
        }
        assert!(url("film/x/s/watch/abc").is_err());
    }

    #[test]
    fn only_same_site_posters_and_relative_files() {
        assert_eq!(
            poster("//einthusan.tv/img/a.jpg"),
            Some("https://einthusan.tv/img/a.jpg".into())
        );
        for raw in [
            "//offsite.test/a.jpg",
            "//einthusan.tv.other.test/a.jpg",
            "/../a.jpg",
            "/a.jpg?key=1",
        ] {
            assert!(poster(raw).is_none());
        }
        let links = media(&[
            Some("/play/movie.mp4".into()),
            Some("//offsite.test/list.m3u8".into()),
            None,
            None,
            None,
        ]);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0]["url"], "https://einthusan.tv/play/movie.mp4");
    }

    #[test]
    fn never_rewrites_network_addresses_or_offers_a_paid_player() {
        let mut data = [
            Some("https://127.0.0.1/movie.mp4".into()),
            Some("https://cdn.example.test/master.m3u8".into()),
            None,
            None,
            None,
        ];
        let links = media(&data);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0]["url"], "https://cdn.example.test/master.m3u8");
        for pos in 2..5 {
            data[pos] = Some("true".into());
            assert!(media(&data).is_empty());
            data[pos] = None;
        }
        data[1] = Some("http://media.example.test/movie.mp4".into());
        assert!(media(&data).is_empty());
    }
}
