//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ar/arabmanhwa (Apache-2.0).
const SITE: &str = "https://arabmanhwa.com";
const ORIGINS: &[&str] = &["https://arabmanhwa.com"];
const LANGUAGE: &str = "ar";
const NAME: &str = "ArabManhwa";
const ID: &str = "org.omnira.ar.arabmanhwa";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "ArabManhwa · ar manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

omnira_source_sdk::export_extended_source!(reader::Reader);
