//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/furyosquad (FuryoSquad.kt).
#[path = "../../../../../templates/mihon_fr_catalog_html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.furyosquad";
const NAME: &str = "FuryoSquad";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://www.furyosociety.com";
const ORIGINS: &[&str] = &["https://www.furyosociety.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from FuryoSquad.";
const MODULE: &str = "furyosquad";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/mangas", "/", "/mangas"],
    cards: [
        "div#fs-tous div.fs-card-body",
        "div.fs-card-img-container a@href",
        "span.fs-comic-title a",
        "div.fs-card-img-container img@src",
    ],
    next: "",
    prefix: "series/",
    info: [
        "h1.fs-comic-title",
        "div.comic-info img.comic-cover@src",
        "div.comic-info div.fs-comic-description",
        "",
        "",
        "",
    ],
    chapters: [
        "div.fs-chapter-list div.element",
        "div.title a@href",
        "div.title a@title",
        "div.meta_r",
    ],
    images: ["div.fs-read img[id]", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
