//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/teamx (Filters.kt, TeamX.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.teamx";
const NAME: &str = "Team X";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://fareeqx.com";
const ORIGINS: &[&str] = &["https://fareeqx.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Team X.";
const MODULE: &str = "teamx";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/series/", "/", "/search?keyword={query}"],
    cards: [
        "div.listupd div.bsx",
        "a@href",
        "a@title",
        "img@data-src|src",
    ],
    next: "a[rel=next]",
    prefix: "series/",
    info: [
        "div.author-info-title h1",
        "div.text-right img@src",
        "div.review-content",
        "",
        "",
        "div.review-author-info a",
    ],
    chapters: [
        "div.chapter-card",
        "a@href",
        "div.chapter-info div.chapter-title",
        "@data-date",
    ],
    images: [
        "div.image_list canvas[data-src], div.image_list img[src]",
        "src|data-src",
    ],
    filters: &[
        ("type", "النوع"),
        ("status", "الحالة"),
        ("genre", "التصنيفات"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
