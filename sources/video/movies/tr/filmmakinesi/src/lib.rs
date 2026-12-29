// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, Public, shelves};
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};

struct Registration;

fn cards(path: &str, n: u32, search: bool) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(&format!("{}/{path}", Registration::BASE))?;
    let more = if search {
        !rows(&html, &format!("a[href*='/page/{}/']", n + 1), &[("", "href")], 16)?.is_empty()
    } else { !path.is_empty() };
    let mut list = web::catalog::<Channel<Registration>>(&html, ".posters-4-col a.poster", &[
        ("", "href"), ("strong.poster-title", ""), ("img.wp-post-image", "data-src"),
        ("", "title"), ("img.wp-post-image", "src"),
    ], more)?;
    list.books.retain(|v| !film_controls::coordinate::excluded(&v.title));
    list.has_next_page &= !list.books.is_empty();
    Ok(list)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.filmmakinesi";
    const KEY: &'static str = "filmmakinesi";
    const BASE: &'static str = "https://filmmakinesi.co";
    const NAME: &'static str = "FilmMakinesi";
    const INFO: &'static str = "Filmleri tür, tarih ve popülerliğe göre arayın ve kaynak seçin.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("", "movie")];
    const SEARCH: (&'static str, &'static str) = ("", "s");
    shelves!(
        "latest", "Yeni Filmler", "";
        "popular", "Popüler Filmler", "populer-filmler/";
        "2026", "2026 Filmleri", "yil/2026/";
        "aksiyon", "Aksiyon", "aksiyon-filmleri-hd-izle/";
        "bilim-kurgu", "Bilim Kurgu", "bilim-kurgu-filmleri-hd-izle/";
        "komedi", "Komedi", "komedi-fimleri-hd-izle/";
        "korku", "Korku", "korku-filmleri-hd-izle/";
        "yerli", "Yerli Filmler", "yerli-filmleri-hd-izle/";
    );
    const IFRAMES: &'static str = ".player-container iframe";
    const HAS_ALTERNATIVES: bool = true;
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|entry| entry.0 == section).ok_or(Failure::Unsupported)?;
        let shelf = Self::PATHS[i];
        if n == 1 { return cards(shelf, n, false); }
        if shelf.is_empty() { return Ok(web::empty()); }
        cards(&format!("{shelf}page/{n}/"), n, false)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        let prefix = if n == 1 { String::new() } else { format!("page/{n}/") };
        let term = omnira_source_sdk::simple::encode_query_component(query);
        cards(&format!("{prefix}?s={term}"), n, true)
    }

}

omnira_source_sdk::export_extended_source!(Public<Registration>);
