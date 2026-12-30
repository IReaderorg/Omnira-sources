//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/it/zeurelscan (Apache-2.0).
const SITE: &str = "https://www.zeurelscan.com";
const ORIGINS: &[&str] = &["https://www.zeurelscan.com"];
const LANGUAGE: &str = "it";
const NAME: &str = "ZeurelScan";
const ID: &str = "org.omnira.it.zeurelscan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ZeurelScan · it manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

omnira_source_sdk::export_extended_source!(reader::Reader);
