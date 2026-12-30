//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/chaostrad (ChaosTrad.kt).
#[path = "../../../../../templates/mihon_fr_catalog_html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.chaostrad";
const NAME: &str = "ChaosTrad";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://chaostrad.fr";
const ORIGINS: &[&str] = &["https://chaostrad.fr"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ChaosTrad.";
const MODULE: &str = "chaostrad";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/comics", "/comics", "/comics"],
    cards: [
        "div.series-row",
        "a.btn-pill--series@href",
        "@data-title",
        "img.chapter-thumb__image@src",
    ],
    next: "",
    prefix: "comics/",
    info: [
        "h1.sl-hero__title, h1.navbar-title",
        "a.sl-card img@src",
        ".sl-hero__desc",
        "",
        "",
        "",
    ],
    chapters: ["a.sl-card", "@href", ".sl-card__number", ".sl-card__date"],
    images: ["div.page-container[data-src]", "data-src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
