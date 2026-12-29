//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/fr/hentaiorigines and lib-multisrc/origines (Apache-2.0).
const SITE: &str = "https://hentai-origines.com";
const ORIGINS: &[&str] = &["https://hentai-origines.com"];
const LANGUAGE: &str = "fr";
const NAME: &str = "Hentai Origines";
const ID: &str = "org.omnira.fr.hentaiorigines";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Hentai Origines · fr manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_origines/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
