// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, Public, shelves};
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use bigbull_public::{Players, api::{expiry, name, parse, public, slug}};
use omnira_source_sdk::templates::media::Edition;
use std::collections::BTreeSet;

struct Registration;

fn cards(path: &str, _: u32) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(&format!("{}/{path}", Registration::BASE))?;
    let more = !rows(&html, "button[aria-label='Sonraki sayfa']:not([disabled])", &[("", "")], 8)?.is_empty();
    let mut out = web::catalog::<Channel<Registration>>(&html, "div[data-film]", &[
        ("a[href^='/film/']", "href"), ("", "data-film"), ("img", "src"), ("figcaption", ""),
    ], more)?;
    out.books.retain(|v| name(&v.title).is_some());
    Ok(out)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.venusfilmizle";
    const KEY: &'static str = "venusfilmizle";
    const BASE: &'static str = "https://venusfilmizle.com";
    const NAME: &'static str = "VenusFilmizle";
    const INFO: &'static str = "Tür ve puan seçeneklerine göre filmler, dublaj ve altyazılı kaynaklar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");
    shelves!(
        "latest", "Son Eklenenler", "filmler?siralama=yeni&sayfa={page}";
        "all", "Tüm Filmler", "filmler?sayfa={page}";
        "imdb", "IMDb Vitrin", "imdb?sayfa={page}";
        "trends", "Trend", "trend?sayfa={page}";
        "aksiyon", "Aksiyon", "tur/aksiyon?sayfa={page}";
        "dram", "Dram", "tur/dram?sayfa={page}";
        "komedi", "Komedi", "tur/komedi?sayfa={page}";
        "gerilim", "Gerilim", "tur/gerilim?sayfa={page}";
        "korku", "Korku", "tur/korku?sayfa={page}";
        "bilim-kurgu", "Bilim Kurgu", "tur/bilim-kurgu?sayfa={page}";
        "fantastik", "Fantastik", "tur/fantastik?sayfa={page}";
        "macera", "Macera", "tur/macera?sayfa={page}";
        "aile", "Aile", "tur/aile?sayfa={page}";
        "animasyon", "Animasyon", "tur/animasyon?sayfa={page}";
        "belgesel", "Belgesel", "tur/belgesel?sayfa={page}";
        "romantik", "Romantik", "tur/romantik?sayfa={page}";
        "suc", "Suç", "tur/suc?sayfa={page}";
        "gizem", "Gizem", "tur/gizem?sayfa={page}";
        "tarih", "Tarih", "tur/tarih?sayfa={page}";
        "savas", "Savaş", "tur/savas?sayfa={page}";
    );
    fn list(section: &str, page: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|entry| entry.0 == section).ok_or(Failure::Unsupported)?;
        let pattern = Self::PATHS[i];
        if page != 1 && !pattern.contains("{page}") { return Ok(web::empty()); }
        let path = pattern.replace("{page}", &page.to_string());
        cards(&path, page)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 { return Ok(web::empty()); }
        let url = web::query(&format!("{}/ara", Self::BASE), "q", query)?;
        let data = parse(&web::fetch::<Channel<Self>>(&url)?)?;
        let list = data.as_array().filter(|v| v.len() <= 256).ok_or(Failure::InvalidResponse)?;
        let mut seen = BTreeSet::new();
        let mut found = web::empty();
        for row in list.iter().filter(|r| public(r)) {
            let Some(label) = ["t", "o"].into_iter().find_map(|k| name(row[k].as_str()?)) else { continue };
            if let Some(link) = row["u"].as_str()
                && let Some(item) = web::item::<Channel<Self>>(link, label, row["s"].as_str())
                && seen.insert(item.key.clone())
            { found.books.push(item); }
        }
        Ok(found)
    }

    fn playback_path(path: &str) -> Result<String> {
        let key = path.trim_end_matches('/').strip_prefix("film/").and_then(slug).ok_or(Failure::Permission)?;
        Ok(format!("izle/{key}"))
    }

    fn controls(html: &str, edition: Edition<'_>, choices: &mut Players) -> Result<()> {
        let Some((_, listing)) = html.split_once("window.__lythvm=") else { return Ok(()) };
        if listing.contains("window.__lythvm=") { return Err(Failure::Stale); }
        let body = listing.split_once("</script>").and_then(|(s, _)| s.trim().strip_suffix(';'))
            .filter(|s| s.len() <= 65_536).ok_or(Failure::InvalidResponse)?;
        let doc = parse(body)?;
        if !public(&doc) { return Err(Failure::Unavailable); }
        let end = expiry(&doc).ok_or(Failure::InvalidResponse)?;
        for (group, label) in [("dublaj", "Türkçe Dublaj"), ("altyazi", "Türkçe Altyazı")] {
            let Some(items) = doc[group].as_array().filter(|v| v.len() <= 48) else { continue };
            for item in items.iter().filter(|v| public(v)) {
                if let Some(url) = item["u"].as_str()
                    && let Some(limit) = expiry(item)
                {
                    choices.push(url, label, edition, limit.into_iter().chain(end).min());
                }
            }
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
