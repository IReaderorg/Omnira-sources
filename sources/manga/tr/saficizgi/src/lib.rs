//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/saficizgi (Apache-2.0).
const SITE: &str = "https://saficizgi.com";
const ORIGINS: &[&str] = &["https://saficizgi.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Safi Çizgi";
const ID: &str = "org.omnira.tr.saficizgi";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Safi Çizgi · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
