//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/melapelacomics (Filters.kt, MelapelaComics.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.melapelacomics";
const NAME: &str = "Melapela Comics";
const LANGUAGE: &str = "es";
const SITE: &str = "https://melapelacomics.com";
const ORIGINS: &[&str] = &["https://melapelacomics.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Melapela Comics.";
const MODULE: &str = "melapelacomics";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/{paged}", "", "/{paged}?s={query}"],
    cards: [
        "#loop-content .c-blog_item",
        ".post-title a@href",
        ".post-title a",
        ".c-blog__thumbnail img@data-src",
    ],
    next: "a.nextpostslink",
    prefix: "",
    info: [
        ".c-blog-post h2.item-title",
        "meta[property='og:image']@content",
        "",
        "",
        "",
        ".c-blog-post .post-category a, .item-tags a[rel=tag]",
    ],
    chapters: ["", "", "", ".c-blog-post time.published@datetime"],
    images: [
        ".c-blog-post .entry-content_wrap img:not(.rel-thumb)",
        "src",
    ],
    filters: &[("category_name", "Categoría")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
