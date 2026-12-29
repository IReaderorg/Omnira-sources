//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/hentaiclub (Apache-2.0).
const SITE: &str = "https://www.hentaiclub.net";
const ORIGINS: &[&str] = &["https://www.hentaiclub.net"];
const LANGUAGE: &str = "zh";
const NAME: &str = "绅士会所";
const ID: &str = "org.omnira.zh.hentaiclub";
const KIND: &str = "manga";
const DESCRIPTION: &str = "绅士会所 · zh manga";
const MATURE: bool = true;
const LATEST: bool = false;
#[path = "../../../../../templates/mihon_regional/oneshot.rs"]
mod oneshot;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
