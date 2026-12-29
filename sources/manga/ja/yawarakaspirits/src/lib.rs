//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ja/yawarakaspirits (Apache-2.0).
const SITE: &str = "https://yawaspi.com";
const ORIGINS: &[&str] = &["https://yawaspi.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "やわらかスピリッツ";
const ID: &str = "org.omnira.ja.yawarakaspirits";
const KIND: &str = "manga";
const DESCRIPTION: &str = "やわらかスピリッツ · ja manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
