//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/wanpanman (Apache-2.0).
const SITE: &str = "https://galaxyheavyblow.web.fc2.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "ja";
const NAME: &str = "ワンパンマン";
const ID: &str = "org.omnira.ja.wanpanman";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ワンパンマン · ja manga";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Single>);
