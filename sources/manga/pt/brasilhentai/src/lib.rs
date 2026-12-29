//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/brasilhentai (BrasilHentai.kt, CategoryFilter.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.brasilhentai";
const NAME: &str = "Brasil Hentai";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://brasilhentai.com";
const ORIGINS: &[&str] = &["https://brasilhentai.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Brasil Hentai.";
const MODULE: &str = "brasilhentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/page/{page}", "", "/page/{page}?s={query}"],
    cards: [
        ".content-area article",
        "a[title]@href",
        "a[title]@title",
        "img@src",
    ],
    next: ".next.page-numbers",
    prefix: "",
    info: [
        "h1",
        ".entry-content p a img@src",
        ".entry-content",
        "",
        "",
        ".cat-links a",
    ],
    chapters: ["", "", "", ".entry-date.published@datetime"],
    images: [".entry-content p > img", "src"],
    filters: &[("_category", "Categoria")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
