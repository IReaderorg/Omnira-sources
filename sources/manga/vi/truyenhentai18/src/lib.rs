//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/truyenhentai18 (Apache-2.0).
const SITE: &str = "https://truyenhentai18.net";
const ORIGINS: &[&str] = &["https://truyenhentai18.net"];
const LANGUAGE: &str = "vi";
const NAME: &str = "Truyện Hentai 18+";
const ID: &str = "org.omnira.vi.truyenhentai18";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Truyện Hentai 18+ · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
