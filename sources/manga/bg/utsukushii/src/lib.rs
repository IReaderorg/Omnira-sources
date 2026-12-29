//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/bg/utsukushii and lib-multisrc/mmrcms (Apache-2.0).
const SITE: &str = "https://utsukushii-bg.com";
const ORIGINS: &[&str] = &["https://utsukushii-bg.com"];
const LANGUAGE: &str = "bg";
const NAME: &str = "Utsukushii";
const ID: &str = "org.omnira.bg.utsukushii";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Utsukushii · bg manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PROFILE: &str = "utsukushii";

#[path = "../../../../../templates/mihon_mmrcms/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
