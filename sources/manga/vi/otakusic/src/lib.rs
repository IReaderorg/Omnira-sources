//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/otakusic (Apache-2.0).
const SITE: &str = "https://otakusic.com";
const ORIGINS: &[&str] = &["https://otakusic.com", "https://img.otakusic.com"];
const LANGUAGE: &str = "vi";
const NAME: &str = "Otakusic";
const ID: &str = "org.omnira.vi.otakusic";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Otakusic · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
