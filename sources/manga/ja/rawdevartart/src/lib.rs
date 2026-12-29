//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/rawdevartart and lib-multisrc/rawspa (Apache-2.0).
const SITE: &str = "https://rawdevart.art";
const ORIGINS: &[&str] = &["https://rawdevart.art"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Rawdevart.art";
const ID: &str = "org.omnira.ja.rawdevartart";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Rawdevart.art · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
const TITLE_PREFIX: &str = "g/ne";
const READER_PREFIX: &str = "read/ne";

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_rawspa/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
