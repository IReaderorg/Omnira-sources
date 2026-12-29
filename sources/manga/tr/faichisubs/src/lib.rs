//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/faichisubs (Apache-2.0).
const SITE: &str = "https://faichisubs.com";
const ORIGINS: &[&str] = &["https://faichisubs.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "FaichiSubs";
const ID: &str = "org.omnira.tr.faichisubs";
const KIND: &str = "manga";
const DESCRIPTION: &str = "FaichiSubs · tr manga";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
