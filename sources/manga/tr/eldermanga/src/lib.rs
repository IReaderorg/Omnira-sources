//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/eldermanga and lib-multisrc/uzaymanga (Apache-2.0).
const SITE: &str = "https://eldermanga.com";
const ORIGINS: &[&str] = &["https://eldermanga.com", "https://cdn-el.efsaneler2.can.re"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Elder Manga";
const ID: &str = "org.omnira.tr.eldermanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Elder Manga · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CDN: &str = "https://cdn-el.efsaneler2.can.re";

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_uzaymanga/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
