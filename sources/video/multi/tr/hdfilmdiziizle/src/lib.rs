// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.hdfilmdiziizle";
    const KEY: &'static str = "hdfilmdiziizle";
    const BASE: &'static str = "https://www.hdfilmdiziizle.com";
    const NAME: &'static str = "HDFilmDiziIzle";
    const INFO: &'static str = "Film ve dizileri özgün sayfalarından bulup bölümlerini seçin.";
    const PREFIXES: &'static [(&'static str, &'static str)] =
        &[("dizi/", "series"), ("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("wp-json/wp/v2/search", "search");

    shelves!(
        "series", "Diziler", "dizi/";
        "films", "Filmler", "film/";
        "aile", "Aile", "film-tur/aile/";
        "aksiyon", "Aksiyon", "film-tur/aksiyon/";
        "bilim-kurgu", "Bilim Kurgu", "film-tur/bilim-kurgu/";
        "dram", "Dram", "film-tur/dram/";
        "fantastik", "Fantastik", "film-tur/fantastik/";
        "gerilim", "Gerilim", "film-tur/gerilim/";
        "komedi", "Komedi", "film-tur/komedi/";
        "korku", "Korku", "film-tur/korku/";
        "macera", "Macera", "film-tur/macera/";
        "romantik", "Romantik", "film-tur/romantik/";
        "suc", "Suç", "film-tur/suc/";
        "dizi-aile", "Dizi · Aile", "dizi-tur/aile-dizileri/";
        "dizi-aksiyon", "Dizi · Aksiyon", "dizi-tur/aksiyon-dizileri/";
        "dizi-bilim-kurgu", "Dizi · Bilim Kurgu", "dizi-tur/bilim-kurgu-dizileri/";
        "dizi-dram", "Dizi · Dram", "dizi-tur/dram-dizileri/";
        "dizi-gerilim", "Dizi · Gerilim", "dizi-tur/gerilim-dizileri/";
        "dizi-gizem", "Dizi · Gizem", "dizi-tur/gizem-dizileri/";
        "dizi-korku", "Dizi · Korku", "dizi-tur/korku-dizileri/";
        "dizi-komedi", "Dizi · Komedi", "dizi-tur/komedi-dizileri/";
        "dizi-macera", "Dizi · Macera", "dizi-tur/macera-dizileri/";
        "dizi-suc", "Dizi · Suç", "dizi-tur/suc-dizileri/";
        "dizi-belgesel", "Dizi · Belgesel", "dizi-tur/belgesel/";
        "dizi-fantastik", "Dizi · Fantastik", "dizi-tur/fantastik-diziler/";
        "seri", "Seri Filmler", "seri-boxset-filmler/";
        "dub", "Türkçe Dublaj Filmler", "turkce-dublaj-filmler/";
        "sub", "Türkçe Altyazılı Filmler", "turkce-altyazili-filmler/";
        "popular", "En Çok İzlenen Filmler", "en-cok-izlenen-filmler/";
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
        let url = format!("{url}&per_page=20");
        let text = web::fetch::<Channel<Self>>(&url)?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|_| Failure::InvalidResponse)?;
        let items = value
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
            let Some(href) = row["url"].as_str() else {
                continue;
            };
            let poster = None;
            if let Some(item) = web::item::<Channel<Self>>(href, title, poster)
                && seen.insert(item.key.clone())
            {
                batch.books.push(item);
            }
        }
        Ok(batch)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
