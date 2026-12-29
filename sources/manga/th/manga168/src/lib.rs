//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/manga168 (Apache-2.0).
const SITE: &str = "https://manga168x.com";
const ORIGINS: &[&str] = &["https://manga168x.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "Manga168";
const ID: &str = "org.omnira.th.manga168";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga168 · th manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
