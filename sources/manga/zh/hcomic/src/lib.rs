//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/hcomic (Apache-2.0).
const SITE: &str = "https://h-comic.com";
const ORIGINS: &[&str] = &["https://h-comic.com", "https://h-comic.link"];
const LANGUAGE: &str = "zh";
const NAME: &str = "H-Comic";
const ID: &str = "org.omnira.zh.hcomic";
const KIND: &str = "manga";
const DESCRIPTION: &str = "H-Comic · zh manga";
const MATURE: bool = true;
const LATEST: bool = true;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_regional/svelte.rs"]
pub mod svelte;

omnira_source_sdk::export_extended_source!(reader::Reader);
