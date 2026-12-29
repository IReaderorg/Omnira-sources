//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/torchcomics (Apache-2.0).
const SITE: &str = "https://to-ti.in";
const ORIGINS: &[&str] = &["https://to-ti.in"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Torch Comics";
const ID: &str = "org.omnira.ja.torchcomics";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Torch Comics · ja manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
