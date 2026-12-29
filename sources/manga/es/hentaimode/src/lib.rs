//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/hentaimode (HentaiMode.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.hentaimode";
const NAME: &str = "HentaiMode";
const LANGUAGE: &str = "es";
const SITE: &str = "https://hentaimode.com";
const ORIGINS: &[&str] = &["https://hentaimode.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HentaiMode.";
const MODULE: &str = "hentaimode";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/", "", "/buscar?s={query}"],
    cards: [
        "div.row div[class*='book-list'] > a",
        "@href",
        ".book-description > p",
        "img@src",
    ],
    next: "",
    prefix: "g/",
    info: [
        "div#info-block > div#info h1",
        "div#cover img@src",
        "",
        "",
        "",
        "div.tag-container a.tag",
    ],
    chapters: ["", "", "", ""],
    images: ["", ""],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
