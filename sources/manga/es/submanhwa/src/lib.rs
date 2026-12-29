//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/submanhwa (Filters.kt, Submanhwa.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.submanhwa";
const NAME: &str = "Submanhwa";
const LANGUAGE: &str = "es";
const SITE: &str = "https://submanhwa.com";
const ORIGINS: &[&str] = &["https://submanhwa.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Submanhwa.";
const MODULE: &str = "submanhwa";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/filterList?page={page}&sortBy=views&asc=false",
        "/",
        "/biblioteca?search={query}&page={page}",
    ],
    cards: [".series-card", "a@href", ".series-title", "img@src"],
    next: "li a[rel=next], .lib-pages a[aria-label=Siguiente]",
    prefix: "",
    info: [
        ".sr-info > h1",
        "img.sr-cover@src",
        ".sr-summary > p",
        "",
        ".sr-info .ongoing, .sr-info .ended",
        ".sr-badge.type, .sr-cat, .sr-tag",
    ],
    chapters: ["[id^=chapter-card]", "a.lc-t@href", "a.lc-t", ".lc-d"],
    images: ["#all img", "data-src|src"],
    filters: &[
        ("type", "Tipo"),
        ("status", "Estado"),
        ("genre", "Género"),
        ("sort", "Ordenar"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
