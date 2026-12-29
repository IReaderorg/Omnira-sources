// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, Public, shelves};
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};

struct Registration;

fn cards(path: &str, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(&format!("{}/{path}", Registration::BASE))?;
    let next = n + 1;
    let mut page = bigbull_public::page_of::<Registration>(&html, "div.hdf-item-relative a.item[href]", None)?;
    if !page.books.is_empty() && n > 0 {
        page.has_next_page = !rows(&html,
            &format!("a[href*='page={next}'], a[href*='/page/{next}/']"), &[("", "href")], 32)?.is_empty();
    }
    Ok(page)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.hdfilmizlebest";
    const KEY: &'static str = "hdfilmizlebest";
    const BASE: &'static str = "https://www.hdfilmizle.best";
    const NAME: &'static str = "HDFilmizleBest";
    const INFO: &'static str = "Tür ve kanala göre film ve dizi araması, bölümler ve oynatıcılar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("dizi/", "series"), ("seri-", "series"), ("film/", "movie"), ("", "movie")];
    const SEARCH: (&'static str, &'static str) = ("search", "");
    shelves!(
        "aksiyon", "Aksiyon", "tur/aksiyon/page/{page}/";
        "aile", "Aile", "tur/aile/page/{page}/";
        "animasyon", "Animasyon", "tur/animasyon/page/{page}/";
        "bilim-kurgu", "Bilim Kurgu", "tur/bilim-kurgu/page/{page}/";
        "biyografi", "Biyografi", "tur/biyografi/page/{page}/";
        "dram", "Dram", "tur/dram/page/{page}/";
        "fantastik", "Fantastik", "tur/fantastik/page/{page}/";
        "gerilim", "Gerilim", "tur/gerilim/page/{page}/";
        "komedi", "Komedi", "tur/komedi/page/{page}/";
        "korku", "Korku", "tur/korku/page/{page}/";
        "macera", "Macera", "tur/macera/page/{page}/";
        "romantik", "Romantik", "tur/romantik/page/{page}/";
        "suc", "Suç", "tur/suc/page/{page}/";
        "old", "Eski Filmler", "eski-filmler/?page={page}";
        "local", "Yerli Filmler", "yerli-filmler/?page={page}";
        "collections", "Seri Filmler", "seri-filmler/?page={page}";
        "netflix", "Netflix", "kanal/netflix/page/{page}/";
        "prime", "Prime Video", "kanal/prime-video/page/{page}/";
        "disney", "Disney", "kanal/disney/page/{page}/";
        "hbo", "HBO", "kanal/hbo/page/{page}/";
    );
    fn list(section: &str, page: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|entry| entry.0 == section).ok_or(Failure::Unsupported)?;
        let pattern = Self::PATHS[i];
        if page != 1 && !pattern.contains("{page}") { return Ok(web::empty()); }
        let path = pattern.replace("{page}", &page.to_string());
        cards(&path, page)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 { return Ok(web::empty()); }
        if query.contains(['/', '\\', '?', '#', '%']) || matches!(query, "." | "..") {
            return Err(Failure::Permission);
        }
        let mut page = cards(&format!("search/{}", omnira_source_sdk::simple::encode_query_component(query)), 0)?;
        let value = query.to_lowercase();
        let slug = value.replace(' ', "-");
        page.books.retain(|v| v.title.to_lowercase().contains(&value) || v.key.to_lowercase().contains(&slug));
        Ok(page)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
