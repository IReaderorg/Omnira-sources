//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/jumprookie (Apache-2.0).
const SITE: &str = "https://rookie.shonenjump.com";
const ORIGINS: &[&str] = &["https://rookie.shonenjump.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Jump Rookie!";
const ID: &str = "org.omnira.ja.jumprookie";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Jump Rookie! · ja manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
