//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/longjinman (Apache-2.0).
const SITE: &str = "https://long52.com";
const ORIGINS: &[&str] = &["https://long52.com"];
const LANGUAGE: &str = "zh";
const NAME: &str = "龙禁漫";
const ID: &str = "org.omnira.zh.longjinman";
const KIND: &str = "manga";
const DESCRIPTION: &str = "龙禁漫 · zh manga";
const MATURE: bool = true;
const LATEST: bool = true;
const ALIASES: &[&str] = &[
    "https://long52.com",
    "https://long92.org",
    "https://long91.xyz",
    "https://long91.org",
    "https://long91.com",
    "https://long7.org",
    "https://long5.org",
    "https://longjm.org",
    "https://52longjm.com",
    "https://long9.xyz",
    "https://long6.xyz",
    "https://long82.com",
    "https://long81.com",
    "https://long7.xyz",
    "https://longjm.com",
];

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
