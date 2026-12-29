//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/bocchimanga (Apache-2.0).
const SITE: &str = "https://bocchi-manga.blogspot.com";
const ORIGINS: &[&str] = &["https://bocchi-manga.blogspot.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "BocchiManga";
const ID: &str = "org.omnira.th.bocchimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "BocchiManga · th manga";
const MATURE: bool = true;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
