//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/tenshimanga and lib-multisrc/uzaymanga (Apache-2.0).
const SITE: &str = "https://tenshimanga.com";
const ORIGINS: &[&str] = &["https://tenshimanga.com", "https://cdn-t.efsaneler2.can.re"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Tenshi Manga";
const ID: &str = "org.omnira.tr.tenshimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Tenshi Manga · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CDN: &str = "https://cdn-t.efsaneler2.can.re";

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_uzaymanga/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
