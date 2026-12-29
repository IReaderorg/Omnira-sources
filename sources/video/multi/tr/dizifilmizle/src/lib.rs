// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizifilmizle";
    const KEY: &'static str = "dizifilmizle";
    const BASE: &'static str = "https://dizifilmizle.to";
    const NAME: &'static str = "DiziFilmIzle";
    const INFO: &'static str = "Türkçe filmler ve dizi bölümleri için arama ve oynatıcı seçimi.";
    const PREFIXES: &'static [(&'static str, &'static str)] =
        &[("dizi/", "series"), ("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("api/search", "q");

    shelves!(
        "series", "Diziler", "yabanci-dizi-izle";
        "dub", "Türkçe Dublaj", "turkce-dublaj-filmler";
        "sub", "Türkçe Altyazı", "turkce-altyazili-filmler";
        "tr", "Yerli Filmler", "ulke/turkiye-hd";
        "sets", "Seri Filmler", "seriler";
        "classics", "Efsane Diziler", "efsane-diziler";
        "films", "Filmler", "";
    );

    fn search(
        term: &str,
        page: u32,
    ) -> omnira_regional_video::web::Result<omnira_source_sdk::protocol::BookPage> {
        use bigbull_public::Channel;
        use omnira_regional_video::web;
        use omnira_source_sdk::capabilities::Failure;
        use std::collections::BTreeSet;

        if page != 1 {
            return Ok(web::empty());
        }
        let (path, field) = Self::SEARCH;
        let url = web::query(&format!("{}/{path}", Self::BASE), field, term)?;
        let text = web::fetch::<Channel<Self>>(&url)?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|_| Failure::InvalidResponse)?;
        let items = value["results"]
            .as_array()
            .filter(|r| r.len() <= 256)
            .ok_or(Failure::InvalidResponse)?;
        let mut batch = web::empty();
        let mut seen = BTreeSet::new();
        for row in items {
            let Some(title) = row["title"]
                .as_str()
                .filter(|v| !v.contains(['<', '>']) && !film_controls::coordinate::excluded(v))
            else {
                continue;
            };
            let Some(slug) = row["slug"].as_str().filter(|s| !s.contains('/')) else {
                continue;
            };
            let part = match row["content_type"].as_str() {
                Some("series") => "dizi",
                Some("movie" | "film") => "film",
                _ => continue,
            };
            let href = format!("{part}/{slug}");
            let poster = row["poster_url"].as_str();
            if let Some(item) = web::item::<Channel<Self>>(&href, title, poster)
                && seen.insert(item.key.clone())
            {
                batch.books.push(item);
            }
        }
        Ok(batch)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
