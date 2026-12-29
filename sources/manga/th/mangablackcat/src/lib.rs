//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/mangablackcat (Apache-2.0).
const SITE: &str = "https://mangablackcat.com";
const ORIGINS: &[&str] = &["https://mangablackcat.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "MangaBlackCat";
const ID: &str = "org.omnira.th.mangablackcat";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaBlackCat · th manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/thai_index.rs"]
mod index;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
