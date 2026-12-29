//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/onepunchmanonline and lib-multisrc/solomanga (Apache-2.0).
const SITE: &str = "https://w21.1punchman.com";
const ORIGINS: &[&str] = &[
    "https://w21.1punchman.com",
    "https://blogger.googleusercontent.com",
    "https://bp.blogspot.com",
    "https://images.mangafreak.me",
];
const LANGUAGE: &str = "en";
const NAME: &str = "One Punch Man Online";
const ID: &str = "org.omnira.en.onepunchmanonline";
const KIND: &str = "manga";
const DESCRIPTION: &str = "One Punch Man Online · en manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLE: &str = "One Punch Man";
const LINKS: &str = "#ceo_latest_comics_widget-3 a";

#[path = "../../../../../templates/mihon_solomanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
