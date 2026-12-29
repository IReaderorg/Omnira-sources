//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/shiraiscans (Dto.kt, Filters.kt, ShiraiScans.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.shiraiscans";
const NAME: &str = "Shirai Scans";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://shiraixis.space";
const ORIGINS: &[&str] = &["https://shiraixis.space"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Shirai Scans.";
const MODULE: &str = "shiraiscans";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/biblioteca.php?ajax=true&q=&offset={offset15}",
        "/",
        "/biblioteca.php?ajax=true&q={query}&offset={offset15}",
    ],
    cards: [
        ".library-card",
        "@onclick",
        ".library-title",
        ".library-cover@src",
    ],
    next: "",
    prefix: "",
    info: [
        ".obra-titulo",
        ".obra-capa-grande@src",
        ".obra-sinopse",
        "",
        "",
        ".obra-generos .genero-badge",
    ],
    chapters: [
        ".lista-capitulos .capitulo-item",
        "@href",
        ".capitulo-title",
        ".capitulo-date",
    ],
    images: ["", ""],
    filters: &[("genero", "Gênero")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
