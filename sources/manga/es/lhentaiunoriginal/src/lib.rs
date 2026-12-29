//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/lhentaiunoriginal (Filters.kt, GalleryDto.kt, LHentaiUnoriginal.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.lhentaiunoriginal";
const NAME: &str = "lHentai (unoriginal)";
const LANGUAGE: &str = "es";
const SITE: &str = "https://lhentai.com";
const ORIGINS: &[&str] = &["https://lhentai.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from lHentai (unoriginal).";
const MODULE: &str = "lhentaiunoriginal";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/popular", "/new", "/search?q={query}&lang=es"],
    cards: ["a.grid-card", "@href", "strong", "img.cover__image@src"],
    next: "nav.catalog-pagination > a:last-child",
    prefix: "g/",
    info: ["", "", "", "", "", ""],
    chapters: ["", "", "", ""],
    images: ["", ""],
    filters: &[
        ("_tag", "Etiqueta (slug)"),
        ("_artist", "Artista (slug)"),
        ("_kind", "Categoría (slug)"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
