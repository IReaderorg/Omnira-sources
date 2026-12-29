//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/superhentai (Filters.kt, SuperHentai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.superhentai";
const NAME: &str = "Super Hentai";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://superhentai.blog";
const ORIGINS: &[&str] = &["https://superhentai.blog"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Super Hentai.";
const MODULE: &str = "superhentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/{paged}", "", "/{paged}?s={query}"],
    cards: ["div.thumb > a[href][title]", "@href", "@title", ""],
    next: "a.next.page-numbers",
    prefix: "",
    info: [
        "#cn-article h1",
        "meta[property='og:image']@content",
        "#cn-article .description > p",
        "",
        "",
        "#cn-article .category a",
    ],
    chapters: ["", "", "", ""],
    images: ["#cn-article .description .gallery img", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
