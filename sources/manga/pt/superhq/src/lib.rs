//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/superhq (Filters.kt, SuperHQ.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.superhq";
const NAME: &str = "SuperHQ";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://www.superhq.net";
const ORIGINS: &[&str] = &["https://www.superhq.net"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from SuperHQ.";
const MODULE: &str = "superhq";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/{paged}", "", "/{paged}?s={query}"],
    cards: [
        "section.post-list-grade article.item-post-grade",
        ".entry-title a@href",
        ".entry-title a",
        ".entry-featured-media img@data-lazy-src|src",
    ],
    next: ".wp-pagenavi a.larger",
    prefix: "",
    info: [
        ".page-title h1",
        "meta[property='og:image']@content",
        "",
        "",
        "",
        "ul.cats a, .page-title ul.tags a",
    ],
    chapters: [
        "",
        "",
        "",
        "meta[property='article:published_time']@content",
    ],
    images: [".entry.single img", "data-lazy-src|src"],
    filters: &[("_category", "Categoria")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
