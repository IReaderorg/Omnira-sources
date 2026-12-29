//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/mikudoujin (Apache-2.0).
const SITE: &str = "https://miku-doujin.com";
const ORIGINS: &[&str] = &["https://miku-doujin.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "MikuDoujin";
const ID: &str = "org.omnira.th.mikudoujin";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MikuDoujin · th manga";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
