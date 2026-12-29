//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/comics18 (Comics18.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.comics18";
const NAME: &str = "Comics18";
const LANGUAGE: &str = "es";
const SITE: &str = "https://comics18.org";
const ORIGINS: &[&str] = &["https://comics18.org"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Comics18.";
const MODULE: &str = "comics18";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/{paged}", "", "/{paged}?s={query}"],
    cards: ["article:not(.tag-vip)", "a[href]@href", "h3", "img@src"],
    next: "a.next.page-numbers",
    prefix: "",
    info: [
        "h1.title",
        "meta[property='og:image']@content",
        "",
        "",
        "",
        ".st-post-tags a",
    ],
    chapters: [
        "",
        "",
        "",
        "meta[property='article:published_time']@content",
    ],
    images: [".entry-content p > img", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
