//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/manhwaindo and lib-multisrc/manhwaindo (Apache-2.0).
const SITE: &str = "https://www.manhwaindo.my";
const ORIGINS: &[&str] = &["https://www.manhwaindo.my"];
const LANGUAGE: &str = "id";
const NAME: &str = "Manhwa Indo";
const ID: &str = "org.omnira.id.manhwaindo";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Manhwa Indo · id manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_manhwaindo/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
