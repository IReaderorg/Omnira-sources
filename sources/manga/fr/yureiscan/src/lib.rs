//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/yureiscan (SearchResultDto.kt, YureiScan.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.yureiscan";
const NAME: &str = "Yurei Scan";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://yurei-scan.fr";
const ORIGINS: &[&str] = &["https://yurei-scan.fr"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Yurei Scan.";
const MODULE: &str = "yureiscan";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/manga_list", "/", "/search?q={query}"],
    cards: ["a.manga-card", "@href", "h2", "img@src"],
    next: "",
    prefix: "manga.php?id=",
    info: [
        "h1.manga-title",
        "img.manga-cover@src",
        ".synopsis-section p",
        "",
        "",
        ".genres-list .genre-tag",
    ],
    chapters: [
        "a.chapter-card",
        "@href",
        ".chapter-number",
        ".chapter-date",
    ],
    images: ["#pagesContainer img.page-image", "data-src|src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
