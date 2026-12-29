// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, Public, shelves};
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use bigbull_public::Players;
use omnira_regional_video::web::field;
use omnira_source_sdk::templates::media::Edition;

struct Registration;

fn cards(path: &str, _n: u32) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(&format!("{}/{path}", Registration::BASE))?;
    let mut page = if path.is_empty() {
        web::catalog::<Channel<Registration>>(&html, ".editor-slide", &[
            ("a.editor-cta[href]", "href"), ("h3", ""), ("a.editor-poster img", "src"),
        ], false)?
    } else {
        let more = !rows(&html, "a[rel=next]", &[("", "href")], 8)?.is_empty();
        web::catalog::<Channel<Registration>>(&html, "article.movie-card", &[
            ("a[href*='/film/']", "href"), ("h3.movie-title", ""), ("img", "src"),
        ], more)?
    };
    page.books.retain(|b| !film_controls::coordinate::excluded(&b.title));
    Ok(page)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.izlefilm";
    const KEY: &'static str = "izlefilm";
    const BASE: &'static str = "https://izlefilm.net";
    const NAME: &'static str = "IzleFilm";
    const INFO: &'static str = "Editörün önerileri ve türlere göre film arşivi.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("arama", "q");
    shelves!(
        "editors", "Seçkiler", "";
        "latest", "Son Eklenen", "filmler?sayfa={page}";
        "rating", "IMDb En Yüksek", "filmler?sirala=imdb_desc&sayfa={page}";
        "aksiyon", "Aksiyon", "filmler?tur=Aksiyon&sayfa={page}";
        "komedi", "Komedi", "filmler?tur=Komedi&sayfa={page}";
        "dram", "Dram", "filmler?tur=Dram&sayfa={page}";
        "korku", "Korku", "filmler?tur=Korku&sayfa={page}";
        "gerilim", "Gerilim", "filmler?tur=Gerilim&sayfa={page}";
        "bilim-kurgu", "Bilim Kurgu", "filmler?tur=Bilim-Kurgu&sayfa={page}";
        "animasyon", "Animasyon", "filmler?tur=Animasyon&sayfa={page}";
        "romantik", "Romantik", "filmler?tur=Romantik&sayfa={page}";
        "macera", "Macera", "filmler?tur=Macera&sayfa={page}";
        "fantastik", "Fantastik", "filmler?tur=Fantastik&sayfa={page}";
    );
    fn list(section: &str, page: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|entry| entry.0 == section).ok_or(Failure::Unsupported)?;
        let pattern = Self::PATHS[i];
        if page != 1 && !pattern.contains("{page}") { return Ok(web::empty()); }
        let path = pattern.replace("{page}", &page.to_string());
        cards(&path, page)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        cards(&format!("arama?q={}&sayfa={n}", omnira_source_sdk::simple::encode_query_component(query)), n)
    }

    fn controls(html: &str, edition: Edition<'_>, choices: &mut Players) -> Result<()> {
        let selector = format!("div.source-tabs button[data-player-url]:not([disabled]){}", film_controls::PASSIVE);
        for row in rows(html, &selector, &[("", "data-player-url"), ("span", "")], 48)? {
            if let Some(url) = field(&row, 0) {
                choices.push(url, field(&row, 1).unwrap_or(""), edition, None);
            }
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
