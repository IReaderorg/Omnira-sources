//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/voratoon (Apache-2.0).
const SITE: &str = "https://voratoon.co";
const ORIGINS: &[&str] = &["https://voratoon.co"];
const LANGUAGE: &str = "id";
const NAME: &str = "VoraToon";
const ID: &str = "org.omnira.id.voratoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "VoraToon · id manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
