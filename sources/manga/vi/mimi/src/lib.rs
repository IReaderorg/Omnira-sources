//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/mimi (Apache-2.0).
const SITE: &str = "https://mimihentai.moe";
const ORIGINS: &[&str] = &["https://mimihentai.moe"];
const LANGUAGE: &str = "vi";
const NAME: &str = "MiMi";
const ID: &str = "org.omnira.vi.mimi";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MiMi · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
