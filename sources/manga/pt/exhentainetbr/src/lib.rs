//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/exhentainetbr (ExHentaiNetBR.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.exhentainetbr";
const NAME: &str = "ExHentai.net.br";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://exhentai.net.br";
const ORIGINS: &[&str] = &["https://exhentai.net.br"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ExHentai.net.br.";
const MODULE: &str = "exhentainetbr";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/lista-de-mangas/page/{page}", "", "/page/{page}?s={query}"],
    cards: [
        "article.itemP",
        "a@href",
        "h3",
        "img@data-lazy-src|data-src|data-cfsrc|src",
    ],
    next: ".content-pagination li.active + li:not(.next)",
    prefix: "manga/",
    info: [
        ".ex-manga-titles h1",
        ".ex-manga-cover-box img@data-lazy-src|data-src|data-cfsrc|src",
        ".ex-manga-synopsis .gerens-content p",
        "",
        "",
        ".ex-tags-section a.ex-badge-tag",
    ],
    chapters: ["a.ex-chapter-row", "@href", ".ex-ch-left", ".ex-ch-date"],
    images: [
        "div.manga_image > img",
        "data-lazy-src|data-src|data-cfsrc|src",
    ],
    filters: &[("letra", "Letra")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
