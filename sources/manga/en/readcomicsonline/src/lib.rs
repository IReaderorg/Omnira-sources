//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/readcomicsonline and lib-multisrc/mmrcms (Apache-2.0).
const SITE: &str = "https://readcomicsonline.ru";
const ORIGINS: &[&str] = &["https://readcomicsonline.ru"];
const LANGUAGE: &str = "en";
const NAME: &str = "Read Comics Online";
const ID: &str = "org.omnira.en.readcomicsonline";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Comics Online · en manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PROFILE: &str = "readcomicsonline";

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_mmrcms/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
