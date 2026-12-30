//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/drakescans and lib-multisrc/vinetheme (Apache-2.0).
const SITE: &str = "https://drakecomic.net";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "en";
const NAME: &str = "Drake Scans";
const ID: &str = "org.omnira.en.drakescans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Drake Scans · en manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;

#[path = "../../../../../templates/mihon_vinetheme/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
