//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/whytoon (Apache-2.0).
const SITE: &str = "https://whytoon.com";
const ORIGINS: &[&str] = &["https://whytoon.com", "https://storage.whytoon.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "WhyToon";
const ID: &str = "org.omnira.th.whytoon";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "WhyToon · th manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/thai_episodes.rs"]
mod episodes;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
