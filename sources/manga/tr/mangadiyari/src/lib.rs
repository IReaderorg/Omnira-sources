//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/mangadiyari (Apache-2.0).
const SITE: &str = "https://mangadiyari.com";
const ORIGINS: &[&str] = &["https://mangadiyari.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Manga Diyarı";
const ID: &str = "org.omnira.tr.mangadiyari";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Diyarı · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/turkish.rs"]
mod series;
const AERO: bool = false;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
