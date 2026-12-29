//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/zettahq (Filters.kt, ZettaHQ.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.zettahq";
const NAME: &str = "ZettaHQ";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://zettahq.com";
const ORIGINS: &[&str] = &["https://zettahq.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ZettaHQ.";
const MODULE: &str = "zettahq";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/page/{page}", "", "/page/{page}?s={query}"],
    cards: ["div.post-item article", "h3 a@href", "h3 a", "img@src"],
    next: ".next.page-numbers",
    prefix: "",
    info: [
        "h1",
        ".content-container article img:first-child@src",
        "",
        "",
        "",
        ".tags > a.tag",
    ],
    chapters: ["", "", "", ""],
    images: [".content-container article img", "src"],
    filters: &[("tag", "Tag")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
