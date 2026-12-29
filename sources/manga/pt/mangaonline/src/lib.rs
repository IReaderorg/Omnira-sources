//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/mangaonline (MangaOnline.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.mangaonline";
const NAME: &str = "Manga Online";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://mangabr.blog";
const ORIGINS: &[&str] = &["https://mangabr.blog"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manga Online.";
const MODULE: &str = "mangaonline";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/manga/{paged}", "", "/{paged}?s={query}"],
    cards: [".manga-card-modern, .manga-card", "a@href", "h3", "img@src"],
    next: "a.next.page-numbers",
    prefix: "manga/",
    info: [
        "h1.manga-title",
        "img.manga-cover-image@src",
        ".synopsis-content",
        "",
        "",
        ".manga-tag",
    ],
    chapters: [
        ".chapters-list li.chapter-item",
        "a.chapter-link@href",
        ".chapter-number",
        ".chapter-date",
    ],
    images: ["img.chapter-image", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
