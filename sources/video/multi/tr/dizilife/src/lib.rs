// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;

fn grid(url: &str, page: u32, searching: bool) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut items = web::catalog::<Channel<Registration>>(&html, "a[href]", &[
        ("", "href"),
        ("article.media-card div.font-display", ""),
        ("article.media-card img", "data-src"),
        ("article.media-card img", "alt"),
        ("article.media-card img", "src"),
    ], false)?;
    items.books.retain(|book| {
        !film_controls::coordinate::excluded(&book.title)
            && !(searching && page > 1 && book.key.contains("/film/"))
    });
    if !items.books.is_empty() {
        let next = "a[rel=next]";
        items.has_next_page = !rows(&html, next, &[("", "href")], 12)?.is_empty();
    }
    Ok(items)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizilife";
    const KEY: &'static str = "dizilife";
    const BASE: &'static str = "https://dizi87.life";
    const NAME: &'static str = "DiziLife";
    const INFO: &'static str = "Dizi arşivi, türler ve filmler için herkese açık seçenekler.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("film/", "movie"),
    ];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");

    shelves!(
        "series", "Diziler", "diziler?page={page}";
        "movies", "Filmler", "filmler?page={page}";
        "action", "Aksiyon", "tur/aksiyon?series_page={page}";
        "romance", "Romantik", "tur/romantik?series_page={page}";
        "science", "Bilim Kurgu", "tur/bilim-kurgu?series_page={page}";
        "comedy", "Komedi", "tur/komedi?series_page={page}";
    );

    fn list(key: &str, page: u32) -> Result<BookPage> {
        let n = Self::LISTS.iter().position(|v| v.0 == key).ok_or(Failure::Unsupported)?;
        let path = Self::PATHS[n];
        if page > 1 && !path.contains("{page}") { return Ok(web::empty()); }
        let path = path.replace("{page}", &page.to_string());
        grid(&format!("{}/{path}", Self::BASE), page, false)
    }

    const IFRAMES: &'static str = "iframe:not([src*='/player/']):not([data-src*='/player/']):not([data-lazy-src])";

    fn controls(html: &str, edition: omnira_source_sdk::templates::media::Edition<'_>,
        choices: &mut bigbull_public::Players) -> Result<()>
    {
        let selector = format!("iframe[data-lazy-src]:not([srcdoc]):not(.ad):not(.trailer){}", film_controls::PASSIVE);
        for row in rows(html, &selector, &[("", "data-src"), ("", "data-lazy-src"), ("", "title")], 64)? {
            if let Some(url) = web::field(&row, 0).or_else(|| web::field(&row, 1))
                && !url.contains("/player/")
            {
                choices.push(url, web::field(&row, 2).unwrap_or_default(), edition, None);
            }
        }
        Ok(())
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let url = web::query(&format!("{}/ara", Self::BASE), "q", query)?;
        grid(&format!("{url}&series_page={page}"), page, true)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
