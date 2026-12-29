//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/mangaxiaosi (Apache-2.0).
const SITE: &str = "https://www.jjmhw2.top";
const ORIGINS: &[&str] = &["https://www.jjmhw2.top"];
const LANGUAGE: &str = "zh";
const NAME: &str = "Manga Xiao Si";
const ID: &str = "org.omnira.zh.mangaxiaosi";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Manga Xiao Si · zh manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
const ALIASES: &[&str] = &[
    "https://www.jjmhw2.top",
    "https://www.jjmh.top",
    "https://mxs13.cc",
];

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
