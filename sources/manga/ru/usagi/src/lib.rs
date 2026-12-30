//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/usagi and lib-multisrc/grouple. See NOTICE.
const SITE: &str = "https://web.usagi.one";
const ORIGINS: &[&str] = &["https://web.usagi.one"];
const LANGUAGE: &str = "ru";
const NAME: &str = "Usagi";
const ID: &str = "org.omnira.ru.usagi";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Usagi · ru manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PROFILE: &str = "usagi";

#[path = "../../../../../templates/mihon_grouple/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
