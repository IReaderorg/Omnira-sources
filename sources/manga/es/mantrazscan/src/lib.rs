//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/mantrazscan (ChapterDatesDto.kt, GenreFilter.kt, MantrazScan.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.mantrazscan";
const NAME: &str = "Mantraz Scan";
const LANGUAGE: &str = "es";
const SITE: &str = "https://mantrazscanss.lat";
const ORIGINS: &[&str] = &["https://mantrazscanss.lat"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Mantraz Scan.";
const MODULE: &str = "mantrazscan";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/explorar/{paged}", "", "/explorar/{paged}?q={query}"],
    cards: [
        "div.s-card",
        "a.s-card-imglink@href",
        "a.s-card-title",
        "img@src",
    ],
    next: "a[href*='/explorar/page/{next}/']",
    prefix: "manga/",
    info: [
        "h1",
        ".series-cover img@src",
        ".series-desc",
        "",
        "",
        "a.genre-tag",
    ],
    chapters: ["a.ch-row", "@href", "", ""],
    images: ["", ""],
    filters: &[("genero", "Género")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
