//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/manhuamanga and lib-multisrc/mccms (Apache-2.0).
const SITE: &str = "https://www.mh03.com";
const ORIGINS: &[&str] = &["https://www.mh03.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫画manga";
const ID: &str = "org.omnira.zh.manhuamanga";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "漫画manga · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;
const MH03: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_mccms/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
