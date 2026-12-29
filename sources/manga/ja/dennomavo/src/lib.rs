//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/dennomavo (Apache-2.0).
const SITE: &str = "https://mavo.takekuma.jp";
const ORIGINS: &[&str] = &["https://mavo.takekuma.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "電脳マヴォ";
const ID: &str = "org.omnira.ja.dennomavo";
const KIND: &str = "manga";
const DESCRIPTION: &str = "電脳マヴォ · ja manga";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
