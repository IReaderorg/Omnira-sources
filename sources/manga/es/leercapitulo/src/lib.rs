//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/leercapitulo (Filters.kt, LeerCapitulo.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.leercapitulo";
const NAME: &str = "LeerCapitulo";
const LANGUAGE: &str = "es";
const SITE: &str = "https://www.leercapitulo.co";
const ORIGINS: &[&str] = &["https://www.leercapitulo.co"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from LeerCapitulo.";
const MODULE: &str = "leercapitulo";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/", "/", "/manga/?q={query}&page={page}"],
    cards: [
        "article.lc-card",
        "a.lc-card-name@href",
        "a.lc-card-name",
        "img@src",
    ],
    next: "a.page-link[rel=next]",
    prefix: "manga/",
    info: [
        "h1",
        ".lc-cover-lg img@src",
        "#sinopsis p:not(.lc-muted)",
        "",
        "",
        "a.badge[href^='/manga/?genre='], a.badge[href^='/manga/?theme=']",
    ],
    chapters: ["a.lc-chapter-row", "@href", ".n", ".d"],
    images: ["#lcPages img[data-src]", "data-src"],
    filters: &[
        ("genre", "Género"),
        ("status", "Estado"),
        ("sort", "Ordenar"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
