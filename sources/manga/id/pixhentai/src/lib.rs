//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/pixhentai and lib-multisrc/oceanwp (Apache-2.0).
const SITE: &str = "https://pixhentai.com";
const ORIGINS: &[&str] = &["https://pixhentai.com"];
const LANGUAGE: &str = "id";
const NAME: &str = "Pix Hentai";
const ID: &str = "org.omnira.id.pixhentai";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Pix Hentai · id manga";
const MATURE: bool = true;
const LATEST: bool = false;
const TAGS: bool = false;

#[path = "../../../../../templates/mihon_oceanwp/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
