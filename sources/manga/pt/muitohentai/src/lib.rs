//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/muitohentai (MuitoHentai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.muitohentai";
const NAME: &str = "Muito Hentai";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://www.muitohentai.com";
const ORIGINS: &[&str] = &["https://www.muitohentai.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Muito Hentai.";
const MODULE: &str = "muitohentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/mangas/{page}",
        "/mangas/{page}",
        "/buscar-manga/?q={query}",
    ],
    cards: [
        "#archive-content article.tvshows",
        "a@href",
        "div.data h3 a",
        "div.poster img@src",
    ],
    next: "",
    prefix: "",
    info: ["title", "#capaAnime img@src", "", "", "", "a.genero_btn"],
    chapters: ["div.backgroundpost h3 > a", "@href", ".", ""],
    images: ["", ""],
    filters: &[],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
