// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, shelves};

mod cards;
mod release;
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
const LAYOUT: cards::Layout = cards::Layout {
    containers: "article.mac, div.anime-grid-modern > div, div.anime-grid-modern > article",
    title: ".mac__title, h3",
    grid: Some("article.mac a[href],div.anime-grid-modern a[href]"),
};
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

    fn list(section: &str, n: u32) -> Result<BookPage, Failure> {
        cards::list::<Self>(section, n, LAYOUT)
    }
    fn search(query: &str, n: u32) -> Result<BookPage, Failure> {
        cards::search::<Self>(query, n, LAYOUT)
    }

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

omnira_source_sdk::export_extended_source!(release::Catalog<Registration, 5>);
