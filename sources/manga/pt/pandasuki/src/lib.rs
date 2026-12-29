//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/pandasuki (Dto.kt, Filters.kt, PandaSuki.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.pandasuki";
const NAME: &str = "Panda Suki";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://pandasuki.net";
const ORIGINS: &[&str] = &["https://pandasuki.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Panda Suki.";
const MODULE: &str = "pandasuki";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/wp-json/wp/v2/manhwa?page={page}&per_page=20",
        "/",
        "/wp-json/wp/v2/manhwa?page={page}&per_page=20",
    ],
    cards: [
        ".elementor-widget-loop-grid .e-loop-item",
        "a[href*='/manhwa/']@href",
        ".elementor-heading-title",
        "img@data-src|src",
    ],
    next: "",
    prefix: "manhwa/",
    info: [
        ".elementor-widget-theme-post-title h1",
        ".elementor-widget-theme-post-featured-image img@data-src|src",
        ".elementor-widget-text-editor",
        "",
        ".status-manhwa",
        "a[href*='/genero/']",
    ],
    chapters: [
        ".lista-capitulos-container a.capitulo-item",
        "@href",
        ".capitulo-titulo",
        ".capitulo-data",
    ],
    images: ["#paginas img", "data-src|src"],
    filters: &[
        ("genero[terms]", "Incluir gêneros"),
        ("genero_exclude", "Excluir gêneros"),
        ("orderby", "Ordenar"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
