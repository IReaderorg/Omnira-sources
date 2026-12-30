//! Adapted in Rust from Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/selfmanga and lib-multisrc/grouple. See NOTICE.
const SITE: &str = "https://1.selfmanga.live";
const ORIGINS: &[&str] = &["https://1.selfmanga.live"];
const LANGUAGE: &str = "ru";
const NAME: &str = "SelfManga";
const ID: &str = "org.omnira.ru.selfmanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "SelfManga · ru manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PROFILE: &str = "selfmanga";

#[path = "../../../../../templates/mihon_grouple/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
