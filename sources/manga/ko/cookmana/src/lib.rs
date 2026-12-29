//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ko/cookmana (Apache-2.0).
const SITE: &str = "https://cookmana12.com";
const ORIGINS: &[&str] = &[
    "https://cookmana12.com",
    "https://smallimage.11toon8.com",
    "https://www.pl3040.com",
];
const LANGUAGE: &str = "ko";
const NAME: &str = "Cookmana";
const ID: &str = "org.omnira.ko.cookmana";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Cookmana · ko manhwa";
const MATURE: bool = true;
const LATEST: bool = true;
const COVERS: &str = "https://smallimage.11toon8.com";
const PAGES: &str = "https://www.pl3040.com";

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
