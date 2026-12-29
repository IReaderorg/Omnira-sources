//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/it/hentaiarchive (CategoryDto.kt, CategoryFilter.kt, HentaiArchive.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.it.hentaiarchive";
const NAME: &str = "HentaiArchive";
const LANGUAGE: &str = "it";
const SITE: &str = "https://www.hentai-archive.com";
const ORIGINS: &[&str] = &["https://www.hentai-archive.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HentaiArchive.";
const MODULE: &str = "hentaiarchive";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/category/hentai-recenti/page/{page}/",
        "",
        "/page/{page}/?s={query}",
    ],
    cards: [
        "article.post-card",
        ".post-card__tile-title a@href",
        ".post-card__tile-title a",
        "img.post-card__image@src",
    ],
    next: "nav[aria-label=Paginazione] a[rel=next]",
    prefix: "",
    info: [
        "h1.title-post",
        "ol.comic__pages img@src",
        ".synopsis__text",
        "",
        "",
        "p.single-post__cats a",
    ],
    chapters: ["", "", "", ""],
    images: ["ol.comic__pages a[data-comic-page]", "href"],
    filters: &[("category_name", "Categoria")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
