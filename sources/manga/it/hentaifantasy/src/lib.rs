//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/it/hentaifantasy (Filters.kt, HentaiFantasy.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.it.hentaifantasy";
const NAME: &str = "HentaiFantasy";
const LANGUAGE: &str = "it";
const SITE: &str = "https://hentaifantasy.it";
const ORIGINS: &[&str] = &["https://hentaifantasy.it"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HentaiFantasy.";
const MODULE: &str = "hentaifantasy";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/most_downloaded/{page}/", "/latest/{page}/", "/search"],
    cards: [
        "article.element",
        "a.thumb@href",
        "div.title > a@title",
        "img.cover@src",
    ],
    next: "",
    prefix: "",
    info: [
        "title",
        "section.comic-hero img@src",
        "div.desc-text",
        "",
        "",
        "div.meta-row div.meta-val > a",
    ],
    chapters: [
        "article.chapter-card",
        "div.chapter-card__title > a@href",
        "div.chapter-card__title > a",
        "div.chapter-card__meta",
    ],
    images: ["", ""],
    filters: &[("_tags", "Generi (id=slug)")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
