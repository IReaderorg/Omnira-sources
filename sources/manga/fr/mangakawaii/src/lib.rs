//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/mangakawaii (MangaKawaii.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.mangakawaii";
const NAME: &str = "Mangakawaii";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://www.mangakawaii.fr";
const ORIGINS: &[&str] = &["https://www.mangakawaii.fr"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Mangakawaii.";
const MODULE: &str = "mangakawaii";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/mangas?sort=views&page={page}",
        "/mangas?sort=last_updated&dir=desc&page={page}",
        "/recherche?q={query}&page={page}",
    ],
    cards: [
        "a.mk-card[href*='/manga/']",
        "@href",
        "p.mk-display",
        "img@src",
    ],
    next: "nav[aria-label=Pagination] a[href]",
    prefix: "manga/",
    info: [
        "h1",
        "img.shadow-2xl@src",
        "[x-ref=desc]",
        "p:has(i.fa-pen-nib)",
        "details p",
        "a[href*=genres]",
    ],
    chapters: ["div.ch-row", "a.ch-num@href", "a.ch-num", "p"],
    images: ["img[id^=pg-]", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
