//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/arabshentai (ArabsHentai.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.arabshentai";
const NAME: &str = "Arabs Hentai";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://arabshentai.com";
const ORIGINS: &[&str] = &["https://arabshentai.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Arabs Hentai.";
const MODULE: &str = "arabshentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/manga/{paged}?orderby=new-manga",
        "/manga/{paged}?orderby=new_chapter",
        "/page/{page}/?s={query}",
    ],
    cards: [
        "#archive-content .wp-manga",
        ".data h3 a@href",
        ".data h3 a",
        "a .poster img@data-cfsrc|data-src|data-lazy-src|bv-data-src|src",
    ],
    next: ".pagination a.arrow_pag i#nextpagination",
    prefix: "",
    info: [
        ".sheader .data h1",
        ".sheader .poster img@data-src|src",
        ".wp-content",
        "",
        "",
        ".data .sgeneros a",
    ],
    chapters: [
        "#chapter-list:not(.oneshot-reader) a[href*='/manga/'], .oneshot-reader .image-item a[href$='style=paged']",
        "@href",
        ".chapternum",
        ".chapterdate",
    ],
    images: [".chapter_image img.wp-manga-chapter-img", "src"],
    filters: &[
        ("op", "العملية"),
        ("genre[]", "التصنيفات"),
        ("status[]", "الحالة"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
