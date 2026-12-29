//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/locorabiazine (Filters.kt, LocoRabiaZine.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.locorabiazine";
const NAME: &str = "Loco Rabia Zine";
const LANGUAGE: &str = "es";
const SITE: &str = "https://locorabia.myportfolio.com";
const ORIGINS: &[&str] = &["https://locorabia.myportfolio.com"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Loco Rabia Zine.";
const MODULE: &str = "locorabiazine";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/work", "", "/work"],
    cards: [
        "section.project-covers a.project-cover",
        "@href",
        ".title",
        "img.cover__img@data-src",
    ],
    next: "",
    prefix: "",
    info: [
        "header.page-header h1.title",
        "img.grid__item-image@data-src",
        "header.page-header p.description",
        "",
        "",
        "",
    ],
    chapters: [
        "#project-modules > .project-module:not(.project-module-text)",
        "@data-id",
        "",
        "",
    ],
    images: [
        ".js-lightbox[data-src], img.grid__item-image[data-src]",
        "data-src",
    ],
    filters: &[(
        "_gallery",
        "Galería (work, completas, viernes-a-capa-y-espada, manga)",
    )],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
