//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/rawkuma and lib-multisrc/natsuid (Apache-2.0).
const SITE: &str = "https://rawkuma.net";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "ja";
const NAME: &str = "Rawkuma";
const ID: &str = "org.omnira.ja.rawkuma";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Rawkuma · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
const FIRST_PAGE_OVERRIDE: bool = false;

#[path = "../../../../../templates/mihon_natsuid/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
