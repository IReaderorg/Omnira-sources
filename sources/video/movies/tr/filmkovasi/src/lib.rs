// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, Public, shelves};
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use base64::{Engine as _, engine::general_purpose::{STANDARD, URL_SAFE}};
use bigbull_public::Players;
use omnira_source_sdk::templates::media::Edition;

struct Registration;

fn cards(path: &str, _n: u32, _search: bool) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(&format!("{}/{path}", Registration::BASE))?;
    let columns = &[(".film-ismi a[href], .poster a[href]", "href"), (".film-ismi a[href]", ""),
        ("img", "data-src"), ("img", "alt"), ("img", "src")];
    let mut found = web::catalog::<Channel<Registration>>(&html, "#listehizala .movie-box", columns, false)?;
    found.books.retain(|v| !film_controls::coordinate::excluded(&v.title));
    found.has_next_page = found.books.len() >= 20;
    Ok(found)
}

// Only a passive, publicly displayed array of frame URLs. Never run a
// player script, interpret a redirect or synthesize a lookup parameter.
fn published(data: &str) -> Option<Vec<String>> {
    if data.len() > 16_384 { return None; }
    let raw = STANDARD.decode(data).or_else(|_| URL_SAFE.decode(data)).ok()?;
    let entries: Vec<String> = serde_json::from_slice(&raw).ok()?;
    (entries.len() <= 32 && entries.iter().all(|s| s.starts_with("https://") && s.len() <= 1024))
        .then_some(entries)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.filmkovasi";
    const KEY: &'static str = "filmkovasi";
    const BASE: &'static str = "https://filmkovasi.co";
    const NAME: &'static str = "FilmKovasi";
    const INFO: &'static str = "Filmler, türler, arama ve film sayfasında yayımlanan oynatıcılar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("", "movie")];
    const SEARCH: (&'static str, &'static str) = ("", "s");
    shelves!(
        "latest", "Son Eklenenler", "";
        "vizyon", "Vizyon", "filmizle/vizyon/";
        "aksiyon", "Aksiyon", "filmizle/aksiyon/";
        "macera", "Macera", "filmizle/macera/";
        "bilim-kurgu", "Bilim Kurgu", "filmizle/bilim-kurgu/";
        "fantastik", "Fantastik", "filmizle/fantastik/";
        "animasyon", "Animasyon", "filmizle/animasyon/";
        "dram", "Dram", "filmizle/dram/";
        "komedi", "Komedi", "filmizle/komedi/";
        "romantik", "Romantik", "filmizle/romantik/";
        "korku", "Korku", "filmizle/korku/";
        "gerilim", "Gerilim", "filmizle/gerilim/";
        "gizem", "Gizem", "filmizle/gizem/";
        "suc", "Suç", "filmizle/suc/";
        "savas", "Savaş", "filmizle/savas/";
        "tarih", "Tarih", "filmizle/tarih/";
        "belgesel", "Belgesel", "filmizle/belgesel/";
        "aile", "Aile", "filmizle/aile/";
        "genclik", "Gençlik", "filmizle/genclik/";
        "cocuk", "Çocuk", "filmizle/cocuk/";
        "muzik", "Müzik", "filmizle/muzik/";
        "spor", "Spor", "filmizle/spor/";
        "tv-film", "TV Film", "filmizle/tv-film/";
        "hint", "Hint", "filmizle/hint/";
        "kore", "Kore", "filmizle/kore/";
        "western", "Western", "filmizle/western/";
    );
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|entry| entry.0 == section).ok_or(Failure::Unsupported)?;
        let shelf = Self::PATHS[i];
        if n == 1 { return cards(shelf, n, false); }
        cards(&format!("{shelf}page/{n}/"), n, false)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        let prefix = if n == 1 { String::new() } else { format!("page/{n}/") };
        let term = omnira_source_sdk::simple::encode_query_component(query);
        cards(&format!("{prefix}?s={term}"), n, true)
    }

    fn controls(html: &str, edition: Edition<'_>, choices: &mut Players) -> Result<()> {
        if html.contains("data-license") || html.contains("requiresLogin") || html.contains("data-drm")
            || html.contains("data-cookie") || html.contains("data-headers")
        {
            return Err(Failure::Unavailable);
        }
        for value in html.split("atob(\"").skip(1).take(8) {
            let Some((raw, rest)) = value.split_once("\")") else { continue };
            if !rest.trim_start().starts_with([')', ';', ',']) { continue; }
            if let Some(items) = published(raw) {
                for frame in items { choices.push(&frame, "", edition, None); }
            }
        }
        Ok(())
    }

}

omnira_source_sdk::export_extended_source!(Public<Registration>);
