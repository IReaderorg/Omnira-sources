//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/novelaschafas (Dto.kt, NovelasChafas.kt).
#[path = "../../../../../templates/mihon_romance/blog.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.novelaschafas";
const NAME: &str = "Novelas Chafas";
const LANGUAGE: &str = "es";
const SITE: &str = "https://novelasmaschafas.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://novelasmaschafas.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Novelas Chafas.";
const MODULE: &str = "novelaschafas";

const ART: &str = "";

omnira_source_sdk::export_extended_source!(reader::Reader);
