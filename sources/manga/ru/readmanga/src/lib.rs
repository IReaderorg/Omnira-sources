//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/readmanga and lib-multisrc/grouple. See NOTICE.
const SITE: &str = "https://a.zazaza.me";
const ORIGINS: &[&str] = &["https://a.zazaza.me"];
const LANGUAGE: &str = "ru";
const NAME: &str = "ReadManga";
const ID: &str = "org.omnira.ru.readmanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ReadManga · ru manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PROFILE: &str = "readmanga";

#[path = "../../../../../templates/mihon_grouple/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
