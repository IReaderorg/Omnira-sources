// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.hdfilmcehennemi2";
    const KEY: &'static str = "hdfilmcehennemi2";
    const BASE: &'static str = "https://www.hdfilmcehennemi2.biz";
    const NAME: &'static str = "HDFilmCehennemi2";
    const INFO: &'static str = "Yıl ve türe göre filmler, dizi listeleri ve oynatıcılar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("dizi/", "series"), ("", "movie")];
    const SEARCH: (&'static str, &'static str) = ("api/search", "q");

    shelves!(
        "series", "Diziler", "dizi-izle/";
        "films", "Filmler", "filmler/";
        "aile", "Aile Filmleri", "tur/aile-filmleri/";
        "aksiyon", "Aksiyon Filmleri", "tur/aksiyon-filmleri-izle/";
        "animasyon", "Animasyon Filmleri", "tur/animasyon-film-izle/";
        "belgesel", "Belgesel", "tur/belgesel-filmleri/";
        "bilim", "Bilim Kurgu Filmleri", "tur/bilim-kurgu-filmleri-izle/";
        "biography", "Biyografi Filmleri", "tur/biyografi-filmleri/";
        "dram", "Dram", "tur/dram-filmleri/";
        "fantastik", "Fantastik", "tur/fantastik-filmleri/";
        "gerilim", "Gerilim", "tur/gerilim-filmleri/";
        "gizem", "Gizem", "tur/gizem-filmleri/";
        "komedi", "Komedi", "tur/komedi-filmleri/";
        "korku", "Korku", "tur/korku-filmleri/";
        "macera", "Macera", "tur/macera-filmleri/";
        "muzik", "Müzik", "tur/muzik-filmleri/";
        "spor", "Spor", "tur/spor-filmleri/";
        "suc", "Suç", "tur/suc-filmleri/";
        "western", "Western", "tur/western-filmleri/";
        "history", "Tarih Filmleri", "tur/tarih-filmleri/";
        "romantik", "Romantik Filmleri", "tur/romantik-filmler/";
        "war", "Savaş Filmleri", "tur/savas-filmleri/";
        "y2026", "2026 Filmleri", "yil/2026/";
        "y2025", "2025 Filmleri", "yil/2025/";
        "y2024", "2024 Filmleri", "yil/2024/";
        "y2023", "2023 Filmleri", "yil/2023/";
        "y2022", "2022 Filmleri", "yil/2022/";
        "y2021", "2021 Filmleri", "yil/2021/";
        "y2020", "2020 Filmleri", "yil/2020/";
        "recommended", "Tavsiye Filmler", "kategori/tavsiye-filmleri-izle/";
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
        let items = value["data"]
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
            let Some(raw) = row["slug"].as_str() else {
                continue;
            };
            let href = raw.trim_matches('/');
            let series = row["contentableType"]
                .as_str()
                .is_some_and(|s| s.to_ascii_lowercase().contains("series"));
            if series != href.starts_with("dizi/") {
                continue;
            }
            let poster = row["posterUrl"].as_str();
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
