//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/lectorjpg (Dto.kt, Filters.kt, LectorJpg.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.lectorjpg";
const NAME: &str = "LectorJPG";
const LANGUAGE: &str = "es";
const SITE: &str = "https://visorjpg.lat";
const ORIGINS: &[&str] = &["https://visorjpg.lat", "https://api.visorjpg.lat"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from LectorJPG.";
const MODULE: &str = "lectorjpg";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/home/trending", "/home/lastest-updates", "/search"],
    cards: ["/data", "slug", "name", "cover_url"],
    next: "",
    prefix: "series/",
    info: [
        "div.grid > h1",
        "",
        "div.grid > div.container > p",
        "",
        "",
        "a[href*='/series?genres'] > span",
    ],
    chapters: ["div.grid > a.group", "@href", "span.truncate", "span.w-fit"],
    images: ["script", "images:"],
    filters: &[("genres", "Géneros")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
