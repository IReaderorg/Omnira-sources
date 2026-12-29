//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangatik (Dto.kt, MangaTik.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.mangatik";
const NAME: &str = "MangaTik";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://mangatik.com";
const ORIGINS: &[&str] = &["https://mangatik.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaTik.";
const MODULE: &str = "mangatik";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/manga?sort=views&page={page}",
        "/latest?page={page}",
        "/manga?q={query}&page={page}",
    ],
    cards: [
        "article.manga-card",
        ".manga-title > a@href",
        ".manga-title > a",
        "img.manga-poster@data-src|src",
    ],
    next: "",
    prefix: "manga/",
    info: ["", "", "", "", "", ""],
    chapters: ["a.chapter-item-card", "@href", "", ""],
    images: ["img.webtoon-image", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
