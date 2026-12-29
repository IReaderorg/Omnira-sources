// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;
fn grid(url: &str, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut page = bigbull_public::page_of::<Registration>(&html, "section.listing-page a.poster-card[href]", None)?;
    let info = rows(&html, ".page-info", &[("", "")], 4)?;
    page.has_next_page = !page.books.is_empty() && info.first().and_then(|row| {
        let (page, max) = web::field(row, 0)?.split_once('/')?;
        let current = page.split_whitespace().next_back()?.parse::<u32>().ok()?;
        Some(current == n && current < max.trim().parse::<u32>().ok()?)
    }).unwrap_or(false);
    Ok(page)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizikorea3";
    const KEY: &'static str = "dizikorea3";
    const BASE: &'static str = "https://dizikorea3.com";
    const NAME: &'static str = "Dizikorea3";
    const INFO: &'static str = "Dizi ve filmler, ülke listeleri ve bölüm seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("film/", "movie"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "latest", "Tüm Diziler", "dizi-arsivi";
        "films", "Filmler", "filmler";
        "china", "Çin Dizileri", "cin-dizileri";
        "japan", "Japon Dizileri", "japon-dizileri";
        "thai", "Tayland Dizileri", "tayland-dizileri";
    );

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|v| v.0 == section).ok_or(Failure::Unsupported)?;
        grid(&format!("{}/{}/sayfa/{n}", Self::BASE, Self::PATHS[i]), n)
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        let url = web::query(&format!("{}/sayfa/{n}", Self::BASE), "s", term)?;
        grid(&url, n)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
