//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/limonmanga and lib-multisrc/uzaymanga (Apache-2.0).
const SITE: &str = "https://limonmanga.com";
const ORIGINS: &[&str] = &["https://limonmanga.com", "https://cdn-l.efsanelerden.men"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Limon Manga";
const ID: &str = "org.omnira.tr.limonmanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Limon Manga · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CDN: &str = "https://cdn-l.efsanelerden.men";

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_uzaymanga/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
