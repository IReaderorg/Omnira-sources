//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/tmohentaiunoriginal (TMOHentaiUnoriginal.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.tmohentaiunoriginal";
const NAME: &str = "TMOHentai (unoriginal)";
const LANGUAGE: &str = "es";
const SITE: &str = "https://tmohentai.app";
const ORIGINS: &[&str] = &["https://tmohentai.app"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from TMOHentai (unoriginal).";
const MODULE: &str = "tmohentaiunoriginal";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/biblioteca?page={page}&order_item=likes_count&order_dir=desc",
        "/biblioteca?page={page}&order_item=creation&order_dir=desc",
        "/biblioteca?page={page}&title={query}",
    ],
    cards: [
        "a.manga-card[href*='/library/']",
        "@href",
        "h3.manga-card__title",
        "img.manga-card__cover@src",
    ],
    next: "ul.pagination li.active + li a[href*='page=']",
    prefix: "library/",
    info: [
        "h1#md-title",
        "img#md-cover@src",
        ".md-info-row--synopsis .md-info-row__value p",
        "",
        ".md-cover-card__status",
        "#md-tags-list span.label-info",
    ],
    chapters: [
        "a.md-preview-read-btn[href*='/view_uploads/']",
        "@href",
        "",
        "",
    ],
    images: [
        "#reader-wrap .reader-img-wrap img",
        "data-src|data-original|src",
    ],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
