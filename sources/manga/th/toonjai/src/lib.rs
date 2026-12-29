//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/toonjai (Apache-2.0).
const SITE: &str = "https://toonjai.com";
const ORIGINS: &[&str] = &["https://toonjai.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "Toonjai";
const ID: &str = "org.omnira.th.toonjai";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Toonjai · th manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/thai_episodes.rs"]
mod episodes;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
