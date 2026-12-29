//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/scantradunion (ScantradUnion.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.scantradunion";
const NAME: &str = "Scantrad Union";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://scantrad-union.com";
const ORIGINS: &[&str] = &["https://scantrad-union.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Scantrad Union.";
const MODULE: &str = "scantradunion";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/projets/",
        "/",
        "/?s={query}&asp_active=1&p_asid=1&p_asp_data=YXNwX2dlbiU1QiU1RD10aXRsZSZjdXN0b21zZXQlNUIlNUQ9bWFuZ2E=",
    ],
    cards: [
        ".index-top3-a",
        "@href",
        ".index-top3-title",
        ".index-top3-bg@style",
    ],
    next: "",
    prefix: "",
    info: [
        ".projet-description h2",
        ".projet-image img@src",
        ".sContent",
        ".nomteam",
        "",
        "",
    ],
    chapters: [".links-projects li", ".btnlel@href", ".chapter-number", ""],
    images: ["#webtoon a img", "data-src|src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
