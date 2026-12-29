//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/vi/kirakira (Apache-2.0).
const SITE: &str = "https://truyenkira.net";
const ORIGINS: &[&str] = &[
    "https://truyenkira.net",
    "https://api.truyenkira.net",
    "https://images.truyenkira.net",
];
const LANGUAGE: &str = "vi";
const NAME: &str = "KiraKira";
const ID: &str = "org.omnira.vi.kirakira";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KiraKira · vi manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
