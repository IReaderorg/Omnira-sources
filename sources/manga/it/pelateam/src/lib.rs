//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/it/pelateam (PelaTeam.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.it.pelateam";
const NAME: &str = "PelaTeam";
const LANGUAGE: &str = "it";
const SITE: &str = "https://pelateam.org";
const ORIGINS: &[&str] = &["https://pelateam.org"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from PelaTeam.";
const MODULE: &str = "pelateam";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/Computer/", "", "/Computer/"],
    cards: [
        "div.listed",
        ".nomeserie a@href",
        ".nomeserie a",
        "a.thumb img@src",
    ],
    next: "",
    prefix: "Computer/",
    info: [
        "div.listed2 .nomeserie a",
        "div.listed2 a.thumb img@src",
        "div.listed2 .riqtesto:not(:has(b))",
        "",
        "",
        "",
    ],
    chapters: ["a[title='Capitolo Italiano']", "@href", "b", ""],
    images: ["script", "imageArray["],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
