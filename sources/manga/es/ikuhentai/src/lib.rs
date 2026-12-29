//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/ikuhentai (Filters.kt, Ikuhentai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.ikuhentai";
const NAME: &str = "Ikuhentai";
const LANGUAGE: &str = "es";
const SITE: &str = "https://ikuhentai.net";
const ORIGINS: &[&str] = &["https://ikuhentai.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Ikuhentai.";
const MODULE: &str = "ikuhentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/{paged}?s=&post_type=wp-manga&m_orderby=views",
        "/{paged}?s=&post_type=wp-manga&m_orderby=latest",
        "/{paged}?s={query}&post_type=wp-manga",
    ],
    cards: [
        "div.page-listing-item .page-item-detail, div.c-tabs-item__content",
        "div.item-thumb > a, div.tab-thumb > a@href",
        "div.item-thumb > a, div.tab-thumb > a@title",
        "img@data-lazy-src|src",
    ],
    next: "a.nextpostslink, div.nav-previous > a",
    prefix: "",
    info: [
        "title",
        "div.summary_image img@data-lazy-src|src",
        "div.description-summary",
        "div.author-content",
        "",
        "div.genres-content a",
    ],
    chapters: [
        "li.wp-manga-chapter",
        "a@href",
        "a",
        "span.chapter-release-date i",
    ],
    images: ["div.reading-content * img", "data-lazy-src|src"],
    filters: &[
        ("genre[]", "Genres"),
        ("status[]", "Estado"),
        ("m_orderby", "Orden"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
