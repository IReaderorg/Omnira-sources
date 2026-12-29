//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/nemesisscans (Apache-2.0).
const SITE: &str = "https://nemesisscans.com";
const ORIGINS: &[&str] = &["https://nemesisscans.com", "https://yahsirou.xyz"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Nemesisscans";
const ID: &str = "org.omnira.tr.nemesisscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Nemesisscans · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
