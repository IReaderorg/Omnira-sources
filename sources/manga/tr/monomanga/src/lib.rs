//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/monomanga (Apache-2.0).
const SITE: &str = "https://monomanga.com.tr";
const ORIGINS: &[&str] = &["https://monomanga.com.tr", "https://cdn.monomanga.com.tr"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Mono Manga";
const ID: &str = "org.omnira.tr.monomanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mono Manga · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
