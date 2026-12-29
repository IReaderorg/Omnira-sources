//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/uk/zenko (Apache-2.0).
const SITE: &str = "https://zenko.online";
const ORIGINS: &[&str] = &[
    "https://zenko.online",
    "https://api.zenko.online",
    "https://storage.zenko.online",
];
const LANGUAGE: &str = "uk";
const NAME: &str = "Zenko";
const ID: &str = "org.omnira.uk.zenko";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Zenko · uk manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
