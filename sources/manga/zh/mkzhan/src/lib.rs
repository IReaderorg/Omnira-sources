//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/mkzhan (Apache-2.0).
const SITE: &str = "https://www.mkzhan.com";
const ORIGINS: &[&str] = &[
    "https://www.mkzhan.com",
    "https://comic.mkzcdn.com",
    "https://oss.mkzcdn.com",
];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫客栈";
const ID: &str = "org.omnira.zh.mkzhan";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "漫客栈 · zh manhua";
const MATURE: bool = false;
const LATEST: bool = true;
const API: &str = "https://comic.mkzcdn.com";
const CDN: &str = "https://oss.mkzcdn.com";

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
