//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/uzaymanga and lib-multisrc/uzaymanga (Apache-2.0).
const SITE: &str = "https://uzaymanga.com";
const ORIGINS: &[&str] = &["https://uzaymanga.com", "https://cdn-u.efsanelerden.men"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Uzay Manga";
const ID: &str = "org.omnira.tr.uzaymanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Uzay Manga · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CDN: &str = "https://cdn-u.efsanelerden.men";

#[path = "../../../../../templates/mihon_uzaymanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
