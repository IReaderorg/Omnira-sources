//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/lectorxd (Dto.kt, Filters.kt, LectorXd.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.lectorxd";
const NAME: &str = "LectorXD";
const LANGUAGE: &str = "es";
const SITE: &str = "https://lectorxd.com";
const ORIGINS: &[&str] = &["https://lectorxd.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from LectorXD.";
const MODULE: &str = "lectorxd";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/catalogo?adult=safe&filters=true&orderBy=rating&page={page}",
        "/catalogo?adult=safe&filters=true&orderBy=recent&page={page}",
        "/catalogo?adult=safe&filters=true&page={page}&search={query}",
    ],
    cards: [
        ".manga-grid a[href]",
        "@href",
        "h4",
        "img@data-src|data-lazy-src|src",
    ],
    next: "a[aria-label='Next page'][href*='page=']",
    prefix: "",
    info: [
        "h1",
        "img.object-contain[src*='/manga/covers/']@data-src|data-lazy-src|src",
        "p.leading-relaxed",
        "",
        "",
        "a[href^='/catalogo?tags=']",
    ],
    chapters: [
        "astro-island[component-url*=ChapterList]",
        "props",
        "chapter",
        "publishAt",
    ],
    images: ["img.page-image", "data-src|data-lazy-src|src"],
    filters: &[
        ("orderBy", "Ordenar"),
        ("types", "Tipo"),
        ("status", "Estado"),
        ("demographics", "Demografía"),
        ("tags", "Géneros"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
