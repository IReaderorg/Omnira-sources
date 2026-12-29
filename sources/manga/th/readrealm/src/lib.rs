//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/th/readrealm (Apache-2.0).
const SITE: &str = "https://readrealm.co";
const ORIGINS: &[&str] = &[
    "https://readrealm.co",
    "https://api.readrealm.co",
    "https://image.readrealm.co",
];
const LANGUAGE: &str = "th";
const NAME: &str = "ReadRealm";
const ID: &str = "org.omnira.th.readrealm";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ReadRealm · th manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
