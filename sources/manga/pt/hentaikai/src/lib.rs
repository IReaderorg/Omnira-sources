//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hentaikai (HentaiKai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.hentaikai";
const NAME: &str = "Hentai Kai";
const LANGUAGE: &str = "pt";
const SITE: &str = "https://hentaikai.com";
const ORIGINS: &[&str] = &["https://hentaikai.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai Kai.";
const MODULE: &str = "hentaikai";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/mangas-hentai/{paged}", "/hentais/{paged}", "/?s={query}"],
    cards: ["a[href]", "@href", "@title", "img@data-lazy-src|src"],
    next: "",
    prefix: "",
    info: ["h1", "li img[data-src]@data-src", "", "", "", ""],
    chapters: ["", "", "", ""],
    images: ["li img[data-src]", "data-src|src"],
    filters: &[("_type", "Tipo")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
