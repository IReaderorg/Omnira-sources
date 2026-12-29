//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/spnmanga (Filters.kt, SpnManga.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.spnmanga";
const NAME: &str = "SpnManga";
const LANGUAGE: &str = "es";
const SITE: &str = "https://www.spnmanga.com";
const ORIGINS: &[&str] = &["https://www.spnmanga.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from SpnManga.";
const MODULE: &str = "spnmanga";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/browse/?page={page}&sort=popular",
        "/browse/?page={page}&sort=latest",
        "/browse/?page={page}&q={query}",
    ],
    cards: [
        "article.grid-item",
        "a.poster@href",
        ".grid-item__name",
        "a.poster img@src",
    ],
    next: "nav.pagination a[aria-label='Next page'][href]",
    prefix: "leer/",
    info: [
        "section.detail h1.detail__title",
        "section.detail .detail__cover img@src",
        "section.detail .detail__syn",
        "",
        "section.detail .detail__facts [data-status]@data-status",
        "section.detail .chips a.chip",
    ],
    chapters: [
        "#chapter-list a.chapter-row",
        "@href",
        ".chapter-row__name",
        "time@datetime",
    ],
    images: ["img[data-index]", "src"],
    filters: &[
        ("sort", "Sort"),
        ("genre", "Genre"),
        ("theme", "Theme"),
        ("type", "Type"),
        ("status", "Status"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
