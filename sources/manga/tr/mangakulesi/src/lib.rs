//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/mangakulesi and lib-multisrc/uzaymanga (Apache-2.0).
const SITE: &str = "https://mangakulesi.com";
const ORIGINS: &[&str] = &["https://mangakulesi.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Manga Kulesi";
const ID: &str = "org.omnira.tr.mangakulesi";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Kulesi · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CDN: &str = "https://mangakulesi.com/upload";

#[path = "../../../../../templates/mihon_uzaymanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
