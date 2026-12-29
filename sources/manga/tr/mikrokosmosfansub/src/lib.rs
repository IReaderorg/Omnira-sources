//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/mikrokosmosfansub (Apache-2.0).
const SITE: &str = "https://mikrokosmos.fans";
const ORIGINS: &[&str] = &["https://mikrokosmos.fans"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Mikrokosmos Fansub";
const ID: &str = "org.omnira.tr.mikrokosmosfansub";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mikrokosmos Fansub · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
