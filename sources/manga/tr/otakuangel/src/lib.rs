//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/otakuangel (Apache-2.0).
const SITE: &str = "https://otakuangel.com";
const ORIGINS: &[&str] = &["https://otakuangel.com", "https://angel.cdnotakuangel.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "OtakuAngel";
const ID: &str = "org.omnira.tr.otakuangel";
const KIND: &str = "manga";
const DESCRIPTION: &str = "OtakuAngel · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
