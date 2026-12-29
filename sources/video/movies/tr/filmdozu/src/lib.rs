// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, Public, shelves};
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use bigbull_public::Players;
use omnira_regional_video::web::field;
use omnira_source_sdk::templates::media::Edition;

struct Registration;

fn cards(path: &str, page: u32) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(&format!("{}/{path}", Registration::BASE))?;
    let selector = "link[rel=next], div.pagination a.page-link i.ri-arrow-right-s-line";
    let more = page != 0 && !rows(&html, selector, &[("", "href")], 8)?.is_empty();
    let mut page = web::catalog::<Channel<Registration>>(&html, "article.card", &[
        ("a[href*='/film/']", "href"), ("h3.card-title", ""), ("img", "data-src"),
        ("img", "alt"), ("img", "src"),
    ], more)?;
    page.books.retain(|b| !film_controls::coordinate::excluded(&b.title));
    Ok(page)
}

// Only a complete literal argument. Do not interpret functions, string
// expressions or event handlers as a URL.
fn argument(call: &str) -> Option<&str> {
    let raw = call.trim().strip_suffix(';').unwrap_or(call.trim()).trim();
    let (link, tail) = raw.strip_prefix("loadSource('")?.split_once('\'')?;
    if !matches!(tail.trim(), ")" | ", this)" | ",this)") || link.contains('\\') { return None; }
    link.starts_with("https://").then_some(link)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.filmdozu";
    const KEY: &'static str = "filmdozu";
    const BASE: &'static str = "https://filmdozu.com";
    const NAME: &'static str = "FilmDozu";
    const INFO: &'static str = "Film türlerini, puanları ve dublaj seçeneklerini inceleyin.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");
    shelves!(
        "latest", "Son Eklenenler", "kesfet?page={page}";
        "rating", "IMDb Puanı", "kesfet?sort=rating&page={page}";
        "dubbing", "Türkçe Dublaj", "dublaj/?page={page}";
        "aksiyon", "Aksiyon", "kategori/aksiyon/sayfa/{page}/";
        "macera", "Macera", "kategori/macera/sayfa/{page}/";
        "bilim-kurgu", "Bilim Kurgu", "kategori/bilim-kurgu/sayfa/{page}/";
        "fantastik", "Fantastik", "kategori/fantastik/sayfa/{page}/";
        "animasyon", "Animasyon", "kategori/animasyon/sayfa/{page}/";
        "komedi", "Komedi", "kategori/komedi/sayfa/{page}/";
        "dram", "Dram", "kategori/dram/sayfa/{page}/";
        "romantik", "Romantik", "kategori/romantik/sayfa/{page}/";
        "aile", "Aile", "kategori/aile/sayfa/{page}/";
        "korku", "Korku", "kategori/korku/sayfa/{page}/";
        "gerilim", "Gerilim", "kategori/gerilim/sayfa/{page}/";
        "gizem", "Gizem", "kategori/gizem/sayfa/{page}/";
        "suc", "Suç", "kategori/suc/sayfa/{page}/";
        "tarih", "Tarih", "kategori/tarih/sayfa/{page}/";
        "savas", "Savaş", "kategori/savas/sayfa/{page}/";
        "belgesel", "Belgesel", "kategori/belgesel/sayfa/{page}/";
        "muzik", "Müzik", "kategori/muzik/sayfa/{page}/";
        "spor", "Spor", "kategori/spor/sayfa/{page}/";
    );
    const IFRAMES: &'static str = "iframe#video-frame[data-src]";
    fn list(section: &str, page: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|entry| entry.0 == section).ok_or(Failure::Unsupported)?;
        let pattern = Self::PATHS[i];
        if page != 1 && !pattern.contains("{page}") { return Ok(web::empty()); }
        let path = pattern.replace("{page}", &page.to_string());
        cards(&path, page)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 { return Ok(web::empty()); }
        cards(&format!("ara?q={}", omnira_source_sdk::simple::encode_query_component(query)), 0)
    }

    fn controls(html: &str, edition: Edition<'_>, choices: &mut Players) -> Result<()> {
        let selector = concat!(".source-strip button[onclick]:not([hidden]):not([disabled]):not([data-drm])",
            ":not([data-cookie]):not([data-headers]):not([data-key]):not([data-referer]):not([data-license])");
        for row in rows(html, selector, &[("", "onclick"), ("", "")], 48)? {
            if let Some(src) = field(&row, 0).and_then(argument) {
                choices.push(src, field(&row, 1).unwrap_or(""), edition, None);
            }
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
