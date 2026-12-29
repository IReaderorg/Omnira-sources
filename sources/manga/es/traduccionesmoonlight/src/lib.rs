//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/traduccionesmoonlight and lib-multisrc/moonlighttl (Apache-2.0).
const SITE: &str = "https://traduccionesmoonlight.com";
const ORIGINS: &[&str] = &["https://traduccionesmoonlight.com"];
const LANGUAGE: &str = "es";
const NAME: &str = "Traducciones Moonlight";
const ID: &str = "org.omnira.es.traduccionesmoonlight";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Traducciones Moonlight · es manga";
const MATURE: bool = true;
const LATEST: bool = true;
const ASTERIA: bool = false;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_moonlighttl/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
