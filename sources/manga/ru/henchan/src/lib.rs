//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/henchan and lib-multisrc/multichan (Apache-2.0).
const SITE: &str = "https://xxl.hentaichan.live";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "ru";
const NAME: &str = "HenChan";
const ID: &str = "org.omnira.ru.henchan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "HenChan · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_multichan/henchan.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
