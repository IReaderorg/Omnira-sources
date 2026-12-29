//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/bryaoi (BRYaoi.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.bryaoi";
const NAME: &str = "BR Yaoi";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://bryaoi.com";
const ORIGINS: &[&str] = &["https://bryaoi.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from BR Yaoi.";
const MODULE: &str = "bryaoi";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/yaoi/page/{page}?s=&cat=-15",
        "",
        "/yaoi/page/{page}?s={query}&cat=-15",
    ],
    cards: [".listagem .item a", "@href", "h2", "img@src"],
    next: ".next.page-numbers",
    prefix: "",
    info: [
        "h1",
        ".serie-capa img@src",
        ".serie-texto p",
        "",
        "",
        ".serie-infos a",
    ],
    chapters: [".capitulos li:has(a)", "a@href", "a", ""],
    images: ["#images_all img", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
