//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/revistasequadrinhos (Filters.kt, RevistasEQuadrinhos.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.revistasequadrinhos";
const NAME: &str = "Revistas e Quadrinhos";
const LANGUAGE: &str = "pt";
const SITE: &str = "https://revistasequadrinhos.com";
const ORIGINS: &[&str] = &["https://revistasequadrinhos.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Revistas e Quadrinhos.";
const MODULE: &str = "revistasequadrinhos";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/category/popular-comics/{paged}",
        "/{paged}",
        "/{paged}?s={query}",
    ],
    cards: [
        "ul.videos > li",
        "a.titulo@href",
        "a.titulo",
        "div.thumb-conteudo img@src",
    ],
    next: ".paginacao li.next",
    prefix: "",
    info: [
        ".post-conteudo h1",
        "meta[property='og:image']@content",
        ".post-texto p",
        "",
        "",
        ".post-tags a",
    ],
    chapters: [
        "",
        "",
        "",
        "meta[property='article:published_time']@content",
    ],
    images: [".post-texto img", "src|data-lazy-src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
