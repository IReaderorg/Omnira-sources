// SPDX-License-Identifier: GPL-3.0-or-later
//! Two independently installed Minika catalogs. Web TV episodes are works
//! in their own right. Programme cards can also list multiple seasons.
use crate::{GO, ORIGINS, archive, catalog, media};
use archive::{Episode, card, episode, path, rows, value};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use serde_json::Value;

pub fn identify(key: &str) -> Result<&str, Failure> {
    let is_episode = key.contains("/bolum/") || key.starts_with("bolum/");
    if path(&format!("/{key}")) != Some(key)
        || archive::preview(key)
        || !(is_episode || !GO && key.starts_with("programlar/"))
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(key)
}

pub fn cards(body: &str) -> Result<Vec<BookItem>, Failure> {
    let (row, link, title) = if GO {
        (
            "div.showcase-item,div.search-item",
            "a[href*='/bolum/']",
            "a.showcase-text span,h2.item-content-title",
        )
    } else {
        (
            "div.showcase",
            "a.showcase-content[href]",
            ".showcase-txt-title,.showcase-lightbox-title",
        )
    };
    let entries = archive::card_rows(body, row, &[(link, "href"), (title, ""), (link, "title")])?;
    Ok(entries
        .iter()
        .filter_map(|(r, image)| {
            let key = path(r.first()?.as_deref()?)?;
            card(key, value(r, &[1, 2])?, image.clone())
        })
        .collect())
}

#[path = "turkish.rs"]
mod turkish;
use turkish::fold;

fn search(query: &str) -> Result<BookPage, Failure> {
    let needle = fold(query);
    let mut books = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    if !needle.is_empty() {
        let routes = if GO {
            let term = encode_query_component(query.trim());
            vec![
                format!("/arama?query={term}"),
                format!("/arama?q={term}"),
                "/webtv".into(),
            ]
        } else {
            vec!["/webtv".into(), "/programlar".into()]
        };
        for route in routes {
            let body = catalog::get(&format!("{}{route}", ORIGINS[0]))?;
            // A denial is terminal. Try the alternate spelling only for a
            // successful search document without the expected results.
            if GO
                && route.starts_with("/arama?")
                && rows(&body, "div.search-item", &[("", "class")])?.is_empty()
            {
                continue;
            }
            for book in cards(&body)? {
                if (fold(&book.title).contains(&needle) || !GO && fold(&book.key).contains(&needle))
                    && seen.insert(book.key.clone())
                {
                    books.push(book);
                    if books.len() > 256 {
                        return Err(Failure::InvalidResponse);
                    }
                }
            }
            if GO {
                break;
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn list(section: &str, query: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    match query {
        Some(q) => search(q),
        None => archive::listing(vec![format!("/{section}")], None, false),
    }
}

pub fn details(key: &str, id: &str) -> Result<BookDetails, Failure> {
    if !GO {
        return archive::details(key, id);
    }
    let mut detail = archive::details(&format!("{key}/"), id)?;
    detail.key = key.into();
    Ok(detail)
}

fn coordinates(label: &str) -> Option<(u32, u32)> {
    let folded = label.to_lowercase();
    let (before, _) = folded.split_once("bölüm")?;
    let parse =
        |s: &str| archive::number(s.trim_end_matches([' ', '.']).split_whitespace().last()?);
    let (season, number) = match before.rsplit_once("sezon") {
        Some((s, n)) => (parse(s)?, n),
        None => (1, before),
    };
    Some((season, parse(number)?))
}

pub fn episodes(key: &str) -> Result<Vec<Episode>, Failure> {
    if key.contains("/bolum/") || key.starts_with("bolum/") {
        let suffix = if GO { "/" } else { "" };
        return Ok(
            episode(&format!("/{key}{suffix}"), Some("Bölüm".into()), 1, 0)
                .into_iter()
                .collect(),
        );
    }
    let body = catalog::get(&format!("{}/{key}", ORIGINS[0]))?;
    // A direct programme advertises its own VideoObject instead of a
    // season directory. Publish just the deferred handle, then check again
    // on selection, including the page's current access flags.
    if body.contains("contentUrl") {
        match streams(&body) {
            Ok(links) if !links.is_empty() => {
                let mut item = episode(&format!("/{key}"), Some("Bölüm".into()), 1, 0)
                    .ok_or(Failure::Unavailable)?;
                item.programme = Some(body);
                return Ok(vec![item]);
            }
            Ok(_) | Err(Failure::Unavailable) => {}
            Err(e) => return Err(e),
        }
    }
    let entries = rows(
        &body,
        "div.showcase",
        &[
            ("a.showcase-content[href*='/bolum/']", "href"),
            (".showcase-txt-title", ""),
        ],
    )?;
    Ok(entries
        .iter()
        .filter_map(|r| {
            let title = value(r, &[1])?;
            let (season, n) = coordinates(&title)?;
            episode(r.first()?.as_deref()?, Some(title), season, n)
        })
        .collect())
}

pub fn streams(html: &str) -> Result<Vec<Value>, Failure> {
    media::public_video(
        html,
        media::Player {
            content_only: !GO,
            extension: GO.then_some(".mp4"),
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cartoons_not_teasers_and_keep_explicit_numbers() {
        assert!(identify("webtv/bolum/example").is_ok());
        assert!(identify("webtv/fragman/example").is_err());
        assert!(identify("webtv/bolum/example?x").is_err());
        assert_eq!(coordinates("Örnek | 3. Sezon 12. Bölüm"), Some((3, 12)));
        assert_eq!(coordinates("Örnek 41. Bölüm"), Some((1, 41)));
        assert_eq!(coordinates("Örnek"), None);
        assert_eq!(coordinates("Örnek | 3.Sezon12.Bölüm"), Some((3, 12)));
        assert_eq!(fold("ÇİĞ ŞÖLEN"), "cig solen");
    }
    #[test]
    fn only_renditions_of_the_same_video() {
        if GO {
            let links=streams(r#"["https://cdn.example.test/film_720p_800k.mp4","https://cdn.example.test/film_1080p_2000k.mp4"]"#).unwrap();
            assert_eq!(links.len(), 2);
            assert_eq!(links[0]["quality"], "720p");
        } else {
            assert!(streams(r#"{"src":"https://cdn.example.test/b.mp4"}"#).is_err());
            let links =
                streams(r#"{"contentUrl":"https:\u002F\u002Fcdn.example.test\u002Ffilm.mp4"}"#)
                    .unwrap();
            assert_eq!(links[0]["url"], "https://cdn.example.test/film.mp4");
        }
    }
}
