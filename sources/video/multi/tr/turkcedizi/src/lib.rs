// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;


impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.turkcedizi";
    const KEY: &'static str = "turkcedizi";
    const BASE: &'static str = "https://turkcedizi.com";
    const NAME: &'static str = "TurkceDizi";
    const INFO: &'static str = "Dizi, anime ve film listeleri, seçilmiş bölüm ve açık yayınlar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("seri/", "series"),
        ("anime/", "series"),
        ("series/", "series"),
        ("film/", "movie"),
    ];
    const SEARCH: (&'static str, &'static str) = ("api/search", "q");
    const EPISODE_QUERY: bool = true;

    shelves!(
        "featured", "Öne Çıkanlar", "";
        "new", "Yeni Eklenenler", "";
        "series", "Diziler", "";
        "movies", "Filmler", "filmler";
    );

    fn cards(section: &str) -> &'static str {
        match section {
            "featured" => "section[class*='featured'] a[href]",
            "new" => "section[class*='newReleases'] a[href]",
            _ => "div[class*='movieGrid'] a[href]",
        }
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        use bigbull_public::api;
        if page > 1 { return Ok(web::empty()); }
        let url = web::query(&format!("{}/api/search", Self::BASE), "q", query)?;
        let value = api::parse(&web::fetch::<Channel<Self>>(&url)?)?;
        let entries = value.as_array().filter(|v| v.len() <= 256).ok_or(Failure::InvalidResponse)?;
        let mut found = web::empty();
        let mut seen = std::collections::BTreeSet::new();
        for row in entries.iter().filter(|v| api::public(v)) {
            let Some(title) = row["title"].as_str().and_then(api::name) else { continue };
            let Some(href) = row["href"].as_str().and_then(web::path::<Channel<Self>>) else { continue };
            if (row["type"] == "series") == href.starts_with("film/") { continue; }
            if let Some(item) = web::item::<Channel<Self>>(href, title, row["posterUrl"].as_str())
                && seen.insert(href)
            {
                found.books.push(item);
            }
        }
        Ok(found)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
