// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.animeler";
    const KEY: &'static str = "animeler";
    const BASE: &'static str = "https://animeler.live";
    const NAME: &'static str = "Animeler";
    const INFO: &'static str = "Türkçe altyazılı anime, türler ve bölüm seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[("", "anime")];
    const SEARCH: (&'static str, &'static str) = ("filtre", "search");
    const EXCLUDE: &'static [&'static str] = &["az", "birlikte", "filtre", "takvim", "genre"];
    const FRAME_LIMIT: usize = 6;

    shelves!(
        "popular", "Popüler", "filtre?sort=popular";
        "latest", "Son Eklenenler", "filtre?sort=latest";
        "action", "Aksiyon", "filtre?genre=Action";
        "comedy", "Komedi", "filtre?genre=Comedy";
        "romance", "Romantik", "filtre?genre=Romance";
        "fantasy", "Fantastik", "filtre?genre=Fantasy";
        "drama", "Dram", "filtre?genre=Drama";
        "adventure", "Macera", "filtre?genre=Adventure";
        "supernatural", "Doğaüstü", "filtre?genre=Supernatural";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
