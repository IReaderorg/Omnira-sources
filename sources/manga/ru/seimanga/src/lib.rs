//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/seimanga and lib-multisrc/grouple. See NOTICE.
const SITE: &str = "https://1.seimanga.me";
const ORIGINS: &[&str] = &["https://1.seimanga.me"];
const LANGUAGE: &str = "ru";
const NAME: &str = "SeiManga";
const ID: &str = "org.omnira.ru.seimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "SeiManga · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PROFILE: &str = "seimanga";

#[path = "../../../../../templates/mihon_grouple/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
