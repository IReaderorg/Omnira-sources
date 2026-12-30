//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/allhentai and lib-multisrc/grouple. See NOTICE.
const SITE: &str = "https://20.allhen.online";
const ORIGINS: &[&str] = &["https://20.allhen.online"];
const LANGUAGE: &str = "ru";
const NAME: &str = "AllHentai";
const ID: &str = "org.omnira.ru.allhentai";
const KIND: &str = "manga";
const DESCRIPTION: &str = "AllHentai · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PROFILE: &str = "allhentai";

#[path = "../../../../../templates/mihon_grouple/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
