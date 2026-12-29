//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/eternalmangas (Dto.kt, EternalMangas.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.eternalmangas";
const NAME: &str = "EternalMangas";
const LANGUAGE: &str = "es";
const SITE: &str = "https://eternalmangas.org";
const ORIGINS: &[&str] = &["https://eternalmangas.org"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from EternalMangas.";
const MODULE: &str = "eternalmangas";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/",
        "/series?page={page}",
        "/series?search={query}&page={page}",
    ],
    cards: ["a.em-series-catalog-card", "@href", "img@alt", "img@src"],
    next: "a[rel=next]",
    prefix: "series/",
    info: [
        "h1",
        "img.em-cover-lg@src",
        "#resume-content",
        "",
        "",
        "#tab-sinopsis .em-badge",
    ],
    chapters: ["", "", "", ""],
    images: ["#em-reader-pages img.em-reader-img", "data-src|src"],
    filters: &[("type", "Tipo"), ("status", "Estado"), ("genre", "Género")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
