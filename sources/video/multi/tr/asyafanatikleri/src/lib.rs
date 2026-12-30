// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, shelves};

use bigbull_public::Channel;
use bigbull_public::api;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
fn more(label: &str, page: u32) -> bool {
    let Some((left, right)) = label.split_once('/') else {
        return false;
    };
    let current = left
        .trim_end()
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|s| s.parse::<u32>().ok());
    let total = right
        .trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|s| s.parse::<u32>().ok());
    current == Some(page) && total.is_some_and(|last| page < last)
}

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.asyafanatikleri";
    const KEY: &'static str = "asyafanatikleri";
    const BASE: &'static str = "https://asyafanatikleri.vip";
    const NAME: &'static str = "AsyaFanatikleri";
    const INFO: &'static str = "Ülkelere göre Asya dizileri ve film arşivi.";
    const PREFIXES: &'static [(&'static str, &'static str)] =
        &[("dizi/", "series"), ("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");

    shelves!(
        "kr", "Kore Dizileri", "kore-dizileri-izle-dq";
        "cn", "Çin Dizileri", "cin-dizileri";
        "jp", "Japon Dizileri", "japon-dizileri";
        "th", "Tayland Dizileri", "tayland-dizileri";
        "series", "Tüm Diziler", "dizi-arsivi";
        "movies", "Filmler", "filmler";
    );

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let i = Self::LISTS
            .iter()
            .position(|x| x.0 == section)
            .ok_or(Failure::Unsupported)?;
        let url = format!("{}/{}", Self::BASE, Self::PATHS[i]);
        let url = if n == 1 {
            url
        } else {
            format!("{url}/sayfa/{n}")
        };
        let html = web::fetch::<Channel<Self>>(&url)?;
        let mut items = web::empty();
        let mut seen = std::collections::BTreeSet::new();
        for row in rows(
            &html,
            "a.poster-card[href]",
            &[
                ("", "href"),
                (".poster-card-title", ""),
                ("img", "alt"),
                ("img", "src"),
                ("img", "data-src"),
            ],
            512,
        )? {
            let Some(path) = web::field(&row, 0).and_then(web::path::<Channel<Self>>) else {
                continue;
            };
            let Some(title) = web::field(&row, 1)
                .or_else(|| web::field(&row, 2))
                .and_then(api::name)
            else {
                continue;
            };
            let image = web::field(&row, 4).or_else(|| web::field(&row, 3));
            if let Some(book) = web::item::<Channel<Self>>(path, title, image)
                && seen.insert(book.key.clone())
            {
                items.books.push(book);
            }
        }
        let pager = rows(&html, ".page-info", &[("", "")], 4)?;
        items.has_next_page = !items.books.is_empty()
            && pager
                .first()
                .and_then(|row| web::field(row, 0))
                .is_some_and(|label| more(label, n));
        Ok(items)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n > 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/ara", Self::BASE), "q", query)?;
        let reply = api::parse(&web::fetch::<Channel<Self>>(&url)?)?;
        let entries = reply["items"]
            .as_array()
            .filter(|v| v.len() <= 256)
            .ok_or(Failure::InvalidResponse)?;
        let mut output = web::empty();
        let mut seen = std::collections::BTreeSet::new();
        for row in entries {
            if !api::public(row) {
                continue;
            }
            let Some(title) = row["title"].as_str().and_then(api::name) else {
                continue;
            };
            let Some(href) = row["url"].as_str().and_then(web::path::<Channel<Self>>) else {
                continue;
            };
            if (row["type"] == "movie") != href.starts_with("film/") {
                continue;
            }
            if let Some(book) = web::item::<Channel<Self>>(href, title, row["poster"].as_str())
                && seen.insert(book.key.clone())
            {
                output.books.push(book);
            }
        }
        Ok(output)
    }
}

omnira_source_sdk::export_extended_source!(
    omnira_regional_video::Guest<
        omnira_regional_video::web::Hosted<bigbull_public::Channel<Registration>>,
        5,
    >
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pager_checks_the_requested_page() {
        assert!(more("Sayfa 2 / 12 sayfa", 2));
        assert!(!more("Sayfa 3 / 12", 2));
        assert!(!more("Sayfa 12 / 12", 12));
        assert!(!more("2 / ?", 2));
    }
}
