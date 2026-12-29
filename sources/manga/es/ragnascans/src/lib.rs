//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/ragnascans (Filters.kt, RagnaScans.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.ragnascans";
const NAME: &str = "Ragna Scans";
const LANGUAGE: &str = "es";
const SITE: &str = "https://lector.ragnascan.xyz";
const ORIGINS: &[&str] = &["https://lector.ragnascan.xyz"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Ragna Scans.";
const MODULE: &str = "ragnascans";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/directorio.php?page={page}&orden=vistas&q=",
        "/directorio.php?page={page}&orden=actualizado&q=",
        "/directorio.php?page={page}&q={query}",
    ],
    cards: [
        ".mod-grid .mod-card",
        "@href",
        ".mod-card-title",
        ".mod-card-cover@src",
    ],
    next: "",
    prefix: "",
    info: [
        "h1",
        ".cover-wrapper img@src",
        "#sinopsisWrapper p",
        "",
        "",
        ".meta-table .meta-row .meta-value a",
    ],
    chapters: [
        "#chaptersContainer .chapter-item",
        "@href",
        ".chapter-item-title h4",
        ".chapter-item-date",
    ],
    images: ["#pagesContainer .page-container img", "src"],
    filters: &[
        ("generos[]", "Géneros"),
        ("estado[]", "Estado"),
        ("tipo[]", "Tipo"),
        ("orden", "Ordenar"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
