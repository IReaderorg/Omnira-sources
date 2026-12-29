//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/mangaportali (Apache-2.0).
const SITE: &str = "https://www.mangaportali.com";
const ORIGINS: &[&str] = &["https://www.mangaportali.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Manga Portalı";
const ID: &str = "org.omnira.tr.mangaportali";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Portalı · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
