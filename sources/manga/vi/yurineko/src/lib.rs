//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/yurineko (Apache-2.0).
const SITE: &str = "https://yurinekoz.com";
const API: &str = "https://api.yurinekoz.com";
const CDN: &str = "https://cdn.yurinekoz.com";
const ORIGINS: &[&str] = &[SITE, API, CDN];
const LANGUAGE: &str = "vi";
const NAME: &str = "YuriNeko";
const ID: &str = "org.omnira.vi.yurineko";
const KIND: &str = "manga";
const DESCRIPTION: &str = "YuriNeko · vi manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
