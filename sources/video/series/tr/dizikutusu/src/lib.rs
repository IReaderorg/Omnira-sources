// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;

fn grid(url: &str, _page: u32, searching: bool) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut items = web::catalog::<Channel<Registration>>(&html, "div.series-box", &[
        (".movie-details .name a", "href"),
        (".movie-details .name a", ""),
        (".poster .img img", "src"),
        (".poster .img img", "alt"),
        (".poster .img img", "data-src"),
    ], false)?;
    items.books.retain(|book| {
        !film_controls::coordinate::excluded(&book.title)
    });
    if !searching && !items.books.is_empty() {
        let next = "a.loadnavi";
        items.has_next_page = !rows(&html, next, &[("", "href")], 12)?.is_empty();
    }
    Ok(items)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizikutusu";
    const KEY: &'static str = "dizikutusu";
    const BASE: &'static str = "https://dizikutusu.com";
    const NAME: &'static str = "DiziKutusu";
    const INFO: &'static str = "Kore dizileri, sezonlar ve yayınlanan oynatıcılar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "latest", "Son Eklenen Diziler", "dizi-arsivi/page/{page}/";
        "popular", "En Çok İzlenenler", "dizi-arsivi/page/{page}/?sort=views";
        "imdb", "IMDB Puanı", "dizi-arsivi/?sort=imdb";
        "korea", "Kore Dizileri", "dizi-kategori/guney-kore-dizileri-izle/page/{page}/";
    );

    fn list(key: &str, page: u32) -> Result<BookPage> {
        let n = Self::LISTS.iter().position(|v| v.0 == key).ok_or(Failure::Unsupported)?;
        let path = Self::PATHS[n];
        if page > 1 && !path.contains("{page}") { return Ok(web::empty()); }
        let path = path.replace("{page}", &page.to_string());
        grid(&format!("{}/{path}", Self::BASE), page, false)
    }

    fn search(q: &str, page: u32) -> Result<BookPage> {
        if page > 1 { return Ok(web::empty()); }
        let url = web::query(&format!("{}/{}", Self::BASE, Self::SEARCH.0), Self::SEARCH.1, q)?;
        grid(&url, page, true)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
