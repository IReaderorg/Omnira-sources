//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/pt/hipertoon and lib-multisrc/hiper. See NOTICE.
const SITE: &str = "https://hipertoon.com";
const ORIGINS: &[&str] = &["https://hipertoon.com"];
const LANGUAGE: &str = "pt-BR";
const NAME: &str = "Hipertoon";
const ID: &str = "org.omnira.pt.hipertoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hipertoon · pt-BR manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_hiper/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
