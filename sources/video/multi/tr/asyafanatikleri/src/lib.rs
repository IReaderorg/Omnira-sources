// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use bigbull_public::api;
struct Registration;


impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.asyafanatikleri";
    const KEY: &'static str = "asyafanatikleri";
    const BASE: &'static str = "https://asyafanatikleri.vip";
    const NAME: &'static str = "AsyaFanatikleri";
    const INFO: &'static str = "Ülkelere göre Asya dizileri ve film arşivi.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("film/", "movie"),
    ];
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
        let i = Self::LISTS.iter().position(|x| x.0 == section).ok_or(Failure::Unsupported)?;
        let url = format!("{}/{}", Self::BASE, Self::PATHS[i]);
        let url = if n == 1 { url } else { format!("{url}/sayfa/{n}") };
        let html = web::fetch::<Channel<Self>>(&url)?;
        let mut items = bigbull_public::page_of::<Self>(&html, "a.poster-card[href]", None)?;
        let pager = rows(&html, ".page-info", &[("", "")], 4)?;
        items.has_next_page = !items.books.is_empty() && pager.first().and_then(|row| {
            let (left, right) = web::field(row, 0)?.split_once('/')?;
            let current = left.split_whitespace().next_back()?.parse::<u32>().ok()?;
            Some(current == n && current < right.trim().parse::<u32>().ok()?)
        }).unwrap_or(false);
        Ok(items)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n > 1 { return Ok(web::empty()); }
        let url = web::query(&format!("{}/ara", Self::BASE), "q", query)?;
        let reply = api::parse(&web::fetch::<Channel<Self>>(&url)?)?;
        let entries = reply["items"].as_array().filter(|v| v.len() <= 256)
            .ok_or(Failure::InvalidResponse)?;
        let mut output = web::empty();
        let mut seen = std::collections::BTreeSet::new();
        for row in entries {
            if !api::public(row) { continue; }
            let Some(title) = row["title"].as_str().and_then(api::name) else { continue };
            let Some(href) = row["url"].as_str().and_then(web::path::<Channel<Self>>) else { continue };
            if (row["type"] == "movie") != href.starts_with("film/") { continue; }
            if let Some(book) = web::item::<Channel<Self>>(href, title, row["poster"].as_str())
                && seen.insert(book.key.clone())
            {
                output.books.push(book);
            }
        }
        Ok(output)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
