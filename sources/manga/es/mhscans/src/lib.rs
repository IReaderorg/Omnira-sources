//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/mhscans (Filters.kt, MHScans.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.mhscans";
const NAME: &str = "MHScans";
const LANGUAGE: &str = "es";
const SITE: &str = "https://mhscans.com";
const ORIGINS: &[&str] = &["https://mhscans.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MHScans.";
const MODULE: &str = "mhscans";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/library?sort=views&page={page}",
        "/library?sort=updated&page={page}",
        "/library?q={query}&page={page}",
    ],
    cards: [
        "div.lib-grid > a[href^='/comics/']",
        "@href",
        "p",
        "img@src",
    ],
    next: "nav.lib-pagination a[aria-label=Siguiente]",
    prefix: "comics/",
    info: [
        ".comic-hero-v2__titlebar h1",
        ".comic-hero-v2__left img.comic-cover__img@src",
        "#comic-description",
        "",
        ".comic-meta__status",
        ".comic-chip-row-box--genres .comic-chip, .comic-chip-row-box--tags .comic-chip",
    ],
    chapters: [
        "a[href^='/leer/'][data-chapter-num]",
        "@href",
        "@data-chapter-label",
        "[data-cl-title] + div > span",
    ],
    images: ["img.page-img", "data-src|src"],
    filters: &[("sort", "Orden"), ("genre", "Género")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
