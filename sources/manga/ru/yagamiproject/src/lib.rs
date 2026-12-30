//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/yagamiproject (Apache-2.0).
const SITE: &str = "https://read.yagami.me";
const ORIGINS: &[&str] = &["https://read.yagami.me"];
const LANGUAGE: &str = "ru";
const NAME: &str = "YagamiProject";
const ID: &str = "org.omnira.ru.yagamiproject";
const KIND: &str = "manga";
const DESCRIPTION: &str = "YagamiProject · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

omnira_source_sdk::export_extended_source!(reader::Reader);
