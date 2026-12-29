//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/yaoiflix (Apache-2.0).
const SITE: &str = "https://yaoiflix.nl";
const ORIGINS: &[&str] = &["https://yaoiflix.nl"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Yaoi Flix";
const ID: &str = "org.omnira.tr.yaoiflix";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Yaoi Flix · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
