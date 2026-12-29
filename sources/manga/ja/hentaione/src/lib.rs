//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/hentaione (Apache-2.0).
const SITE: &str = "https://hentai-one.com";
const ORIGINS: &[&str] = &["https://hentai-one.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Hentai-One";
const ID: &str = "org.omnira.ja.hentaione";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hentai-One · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
