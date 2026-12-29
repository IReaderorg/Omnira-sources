//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/rawsakura and lib-multisrc/rawspa (Apache-2.0).
const SITE: &str = "https://rawsakura.org";
const ORIGINS: &[&str] = &["https://rawsakura.org"];
const LANGUAGE: &str = "ja";
const NAME: &str = "RawSakura";
const ID: &str = "org.omnira.ja.rawsakura";
const KIND: &str = "manga";
const DESCRIPTION: &str = "RawSakura · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
const TITLE_PREFIX: &str = "title/sa";
const READER_PREFIX: &str = "reader/sa";

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_rawspa/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
