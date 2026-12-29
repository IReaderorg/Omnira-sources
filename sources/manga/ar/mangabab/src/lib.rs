//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangabab (Filters.kt, MangaBab.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.mangabab";
const NAME: &str = "Manga Bab";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://mangabab.com";
const ORIGINS: &[&str] = &["https://mangabab.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manga Bab.";
const MODULE: &str = "mangabab";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/search/manga?status=-1&sort=11",
        "/search/manga?status=-1&sort=-1",
        "/search/manga?keyword={query}",
    ],
    cards: [
        "a[href*='/manga/']:not([href*='/chapter-'])",
        "@href",
        ".font-haffer",
        "img@data-original|src",
    ],
    next: "",
    prefix: "manga/",
    info: [
        "h1.font-haffer, h1",
        "img[src*='mangaonl.com'], img[src*='covers/']@src",
        "article[class*='bg-background-detail'], .description, .synopsis, .about",
        "",
        "",
        "a[href*='genre=']",
    ],
    chapters: [
        "a[href*='/chapter-']:not([class*='rounded-2xl'])",
        "@href",
        ".font-semibold",
        ".text-lightgray",
    ],
    images: [
        "img[alt^='Page'], img[src*='mangaonl.com']",
        "src|data-original",
    ],
    filters: &[("genre", "النوع"), ("status", "الحالة")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
