//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/meosua (Apache-2.0).
const SITE: &str = "https://meosua.org";
const ORIGINS: &[&str] = &["https://meosua.org"];
const LANGUAGE: &str = "vi";
const NAME: &str = "MeoSua";
const ID: &str = "org.omnira.vi.meosua";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MeoSua · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
