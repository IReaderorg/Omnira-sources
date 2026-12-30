// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../showtv/src/archive.rs"]
mod archive;
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
pub mod direct;
#[path = "../../showtv/src/lineup.rs"]
mod lineup;
#[path = "../../showtv/src/media.rs"]
mod media;
use lineup::{cards, episodes};
use omnira_cloud_video::renditions;
omnira_source_sdk::export_extended_source!(catalog::Video<3>);

const ID: &str = "org.omnira.tr.atv";
const PROVIDER: &str = "atv";
const NAME: &str = "atv";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.atv.com.tr"];
const DESCRIPTION: &str = "atv dizileri ve klasik dizilerin yayınlanan bölümleri.";
const LINKS: Option<catalog::Links> = Some(archive::resolve);
use archive::{Episode, card, details, episode, index, path, rows, value};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookItem, BookPage},
};
use serde_json::Value;
fn kind(_: &str) -> &'static str {
    "series"
}

const SECTIONS: &[(&str, &str)] = &[("series", "Diziler"), ("classics", "Klasik Diziler")];
const REQUIRE_IMAGE: bool = true;
const SELECT: &str = "a[href]";
const TITLE: &[usize] = &[3, 2, 1];
const EP: &str = "a[href*='-bolum/izle' i]";
const SUFFIX: &str = "/bolumler";

fn identify(key: &str) -> Result<&str, Failure> {
    if !direct::slug(key, 112)
        || matches!(
            key,
            "diziler"
                | "eski-diziler"
                | "klasik-diziler"
                | "programlar"
                | "canli-yayin"
                | "yayin-akisi"
                | "haberler"
                | "a2tv"
                | "adblock"
                | "rss-bilgi"
                | "bize-ulasin"
                | "gizlilik-bildirimi"
                | "veri-politikasi"
                | "uydu-frekanslari"
                | "site-haritasi"
                | "kunye"
                | "reklam"
                | "iletisim"
                | "arama"
        )
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(key)
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    // Prefer the curated catalogues. Only use public episode search when they miss.
    let urls = match search {
        Some(_) => vec!["/diziler".into(), "/klasik-diziler".into()],
        None => vec![
            match section {
                "series" => "/diziler",
                "classics" => "/klasik-diziler",
                _ => return Err(Failure::Unsupported),
            }
            .into(),
        ],
    };
    let page = archive::listing(urls, search, true)?;
    if let Some(query) = search.filter(|_| page.books.is_empty()) {
        return episode_search(query);
    }
    Ok(page)
}

fn episode_search(query: &str) -> Result<BookPage, Failure> {
    let term = omnira_source_sdk::simple::encode_query_component(query.trim());
    let body = catalog::get(&format!("{}/arama?query={term}", ORIGINS[0]))?;
    let mut seen = std::collections::BTreeSet::new();
    let mut books = Vec::new();
    let needle = query.trim().to_lowercase();
    for (row, poster) in archive::card_rows(&body, EP, &[("", "href"), ("", ""), ("img", "alt")])? {
        let Some(route) = row[0].as_deref().and_then(path) else {
            continue;
        };
        let Some((show, _)) = route.split_once('/') else {
            continue;
        };
        let Some(n) = episode_no(show, route) else {
            continue;
        };
        let label = value(&row, &[1, 2]);
        if label.as_deref().is_some_and(archive::preview) {
            continue;
        }
        let title = label
            .and_then(|s| {
                let raw = s
                    .split_once(&format!("{n}."))
                    .map_or(s.as_str(), |(name, _)| name);
                catalog::text(raw).map(str::to_owned)
            })
            .unwrap_or_else(|| show.replace('-', " "));
        if !title.to_lowercase().contains(&needle) && !show.replace('-', " ").contains(&needle) {
            continue;
        }
        if let Some(book) = card(show, title, poster)
            && seen.insert(book.key.clone())
        {
            books.push(book);
            if books.len() > 256 {
                return Err(Failure::InvalidResponse);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn episode_no(work: &str, p: &str) -> Option<u32> {
    let (series, slug) = p.split_once('/')?;
    if series != work {
        return None;
    }
    archive::number(slug.to_ascii_lowercase().strip_suffix("-bolum/izle")?)
}

fn streams(html: &str) -> Result<Vec<Value>, Failure> {
    media::public_video(
        html,
        media::Player {
            hosts: &["atv-vod.ercdn.net", "erbvr.com", "h-cdn.com"],
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn series_and_vod_hosts_are_exact() {
        assert_eq!(episode_no("example", "example/3-bolum/izle"), Some(3));
        assert_eq!(episode_no("example", "other/3-bolum/izle"), None);
        assert_eq!(episode_no("example", "example/3-Bolum/Izle"), Some(3));
        assert_eq!(
            episode_no("example", "example/3-bolum/ozelvideo/izle"),
            None
        );
        assert_eq!(streams(r#"["https://atv-vod.ercdn.net/720p.mp4","https://atv-vod.ercdn.net.evil.test/a.mp4"]"#).unwrap().len(),1);
    }
}
