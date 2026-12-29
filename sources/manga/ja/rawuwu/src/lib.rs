//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/rawuwu and lib-multisrc/rawspa (Apache-2.0).
const SITE: &str = "https://rawuwu.net";
const ORIGINS: &[&str] = &["https://rawuwu.net"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Raw UwU";
const ID: &str = "org.omnira.ja.rawuwu";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Raw UwU · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
const TITLE_PREFIX: &str = "raw/";
const READER_PREFIX: &str = "read/";

#[path = "../../../../../templates/mihon_rawspa/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
