//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/momonga (Apache-2.0).
const SITE: &str = "https://momon-ga.la";
const ORIGINS: &[&str] = &["https://momon-ga.la"];
const LANGUAGE: &str = "ja";
const NAME: &str = "momon:GA";
const ID: &str = "org.omnira.ja.momonga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "momon:GA · ja manga";
const MATURE: bool = true;
const LATEST: bool = false;
#[path = "../../../../../templates/mihon_regional/oneshot.rs"]
mod oneshot;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
