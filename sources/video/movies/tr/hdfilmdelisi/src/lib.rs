// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, Public, shelves};
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use bigbull_public::api::{name, parse, public, slug};
use std::collections::BTreeSet;

struct Registration;

fn cards(path: &str, page_no: u32) -> Result<BookPage> {
    let response = parse(&web::fetch::<Channel<Registration>>(&format!("{}/{path}", Registration::BASE))?)?;
    let list = &response[if page_no == 0 { "results" } else { "films" }];
    let entries = list.as_array().filter(|x| x.len() <= 512).ok_or(Failure::InvalidResponse)?;
    let mut records = web::empty();
    let mut seen = BTreeSet::new();
    for row in entries.iter().filter(|v| public(v)) {
        let Some(raw) = row["slug"].as_str() else { continue };
        let Some(id) = raw.strip_prefix(Registration::BASE).and_then(|s| s.strip_prefix("/film/"))
            .or_else(|| raw.strip_prefix("/film/")).or_else(|| slug(raw))
            .and_then(|s| slug(s.trim_end_matches('/'))) else { continue };
        let Some(title) = row["baslik"].as_str().and_then(name) else { continue };
        if seen.insert(id)
            && let Some(book) = web::item::<Channel<Registration>>(&format!("film/{id}"), title, row["afis"].as_str())
        {
            records.books.push(book);
        }
    }
    records.has_next_page = (1..200).contains(&page_no) && !records.books.is_empty();
    Ok(records)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.hdfilmdelisi";
    const KEY: &'static str = "hdfilmdelisi";
    const BASE: &'static str = "https://hdfilmdelisi1.com";
    const NAME: &'static str = "HDFilmDelisi";
    const INFO: &'static str = "Türler, film araması ve film sayfasındaki kaynaklar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("api/search", "q");
    shelves!(
        "aile", "Aile", "api/films/category/aile?page={page}";
        "aksiyon", "Aksiyon", "api/films/category/aksiyon?page={page}";
        "animasyon", "Animasyon", "api/films/category/animasyon?page={page}";
        "belgeseller", "Belgeseller", "api/films/category/belgeseller?page={page}";
        "bilim-kurgu", "Bilim Kurgu", "api/films/category/bilim-kurgu?page={page}";
        "dram", "Dram", "api/films/category/dram?page={page}";
        "fantastik", "Fantastik", "api/films/category/fantastik?page={page}";
        "gerilim", "Gerilim", "api/films/category/gerilim?page={page}";
        "gizem", "Gizem", "api/films/category/gizem?page={page}";
        "hint", "Hint", "api/films/category/hint?page={page}";
        "komedi", "Komedi", "api/films/category/komedi?page={page}";
        "korku", "Korku", "api/films/category/korku?page={page}";
        "macera", "Macera", "api/films/category/macera?page={page}";
        "muzikal", "Müzikal", "api/films/category/muzikal?page={page}";
        "psikolojik", "Psikolojik", "api/films/category/psikolojik?page={page}";
        "romantik", "Romantik", "api/films/category/romantik?page={page}";
        "savas", "Savaş", "api/films/category/savas?page={page}";
        "suc", "Suç", "api/films/category/suc?page={page}";
        "tarih", "Tarih", "api/films/category/tarih?page={page}";
        "western", "Western", "api/films/category/western?page={page}";
        "yerli", "Yerli", "api/films/category/yerli?page={page}";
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
        cards(&format!("api/search?q={}", omnira_source_sdk::simple::encode_query_component(query)), 0)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
