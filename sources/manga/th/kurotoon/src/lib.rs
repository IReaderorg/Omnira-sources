//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/kurotoon (Apache-2.0).
const SITE: &str = "https://kurotoon.com";
const ORIGINS: &[&str] = &["https://kurotoon.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "KuroToon";
const ID: &str = "org.omnira.th.kurotoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KuroToon · th manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/svelte.rs"]
mod svelte;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
