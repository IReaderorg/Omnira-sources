//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/fenixproject (FenixProject.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.fenixproject";
const NAME: &str = "Fenix Project";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://fenixproject.website";
const ORIGINS: &[&str] = &["https://fenixproject.website"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Fenix Project.";
const MODULE: &str = "fenixproject";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/manhwas?pagina={page}",
        "",
        "/pesquisar?q={query}&pagina={page}",
    ],
    cards: [
        "#works-grid > div",
        "a[href^='/manga/']@href",
        "h3",
        "img@src",
    ],
    next: "a[rel=next]",
    prefix: "manga/",
    info: [
        "main h1",
        "main img[alt]:not([alt=''])@src",
        "",
        "",
        "",
        "a[href*='genero=']",
    ],
    chapters: [
        "div[id^='chapter-card-']",
        "a[href*='/capitulo-']@href",
        "span[title]",
        "span",
    ],
    images: ["img[alt^='Página ']", "src"],
    filters: &[("genero", "Gênero")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
