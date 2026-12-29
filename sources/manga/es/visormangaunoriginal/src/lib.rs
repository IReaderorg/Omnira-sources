//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/visormangaunoriginal (Filters.kt, VisorMangaUnoriginal.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.visormangaunoriginal";
const NAME: &str = "VisorManga (unoriginal)";
const LANGUAGE: &str = "es";
const SITE: &str = "https://visormanga.com";
const ORIGINS: &[&str] = &["https://visormanga.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from VisorManga (unoriginal).";
const MODULE: &str = "visormangaunoriginal";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/biblioteca?page={page}",
        "/",
        "/biblioteca?search={query}&page={page}",
    ],
    cards: [
        ".manga_portada .image-post > a[href*='/manga/']",
        "@href",
        ".chapter-title-updated",
        "img@src",
    ],
    next: "a.page-link[rel=next]",
    prefix: "manga/",
    info: [
        ".breadcrumb li:last-child",
        ".front-page-image img@src",
        ".sinopsis p.content",
        "",
        "",
        ".front-page-image .type-manga .genres-manga-content .genre-entrada",
    ],
    chapters: [
        ".ul-manga-chapter a[href*='/leer/']",
        "@href",
        ".chapter-li-a",
        "",
    ],
    images: ["#image-alls img[data-src]", "data-src"],
    filters: &[("_genre", "Género (slug)")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
