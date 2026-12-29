//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/budingmanhua (Apache-2.0).
const SITE: &str = "https://hxy4.com";
const ORIGINS: &[&str] = &["https://hxy4.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "布丁漫画";
const ID: &str = "org.omnira.zh.budingmanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "布丁漫画 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = false;
const ALIASES: &[&str] = &[
    "https://hxy4.com",
    "https://qimeitj.com",
    "https://hxy10.com",
];

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
