//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/relamanhua (Apache-2.0).
const SITE: &str = "https://m.2024manga.com";
const ORIGINS: &[&str] = &["https://m.2024manga.com", "https://api.manga2026.xyz"];
const LANGUAGE: &str = "zh";
const NAME: &str = "熱辣漫畫";
const ID: &str = "org.omnira.zh.relamanhua";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "熱辣漫畫 · zh manhua";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
