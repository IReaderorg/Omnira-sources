//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/comicgo (Apache-2.0).
const SITE: &str = "https://comicgo.to";
const ORIGINS: &[&str] = &["https://comicgo.to"];
const LANGUAGE: &str = "th";
const NAME: &str = "ComicGo";
const ID: &str = "org.omnira.th.comicgo";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ComicGo · th manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
