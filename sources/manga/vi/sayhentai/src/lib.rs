//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/sayhentai and lib-multisrc/manhwaz (Apache-2.0).
const SITE: &str = "https://sayhentai.cx";
const ORIGINS: &[&str] = &["https://sayhentai.cx"];
const LANGUAGE: &str = "vi";
const NAME: &str = "SayHentai";
const ID: &str = "org.omnira.vi.sayhentai";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "SayHentai · vi manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
const SAY: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_manhwaz/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
