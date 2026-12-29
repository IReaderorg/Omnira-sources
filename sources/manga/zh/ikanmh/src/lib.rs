//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/ikanmh (Apache-2.0).
const SITE: &str = "https://ikanmh.xyz";
const ORIGINS: &[&str] = &["https://ikanmh.xyz", "https://www.jjmhw10.top"];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫小肆韓漫";
const ID: &str = "org.omnira.zh.ikanmh";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "漫小肆韓漫 · zh manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
