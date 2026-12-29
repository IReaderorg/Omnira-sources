//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/koronaxscan (Apache-2.0).
const SITE: &str = "https://project.koronaxscan.my.id";
const ORIGINS: &[&str] = &[
    "https://project.koronaxscan.my.id",
    "https://asw.koronaxscan.my.id",
];
const LANGUAGE: &str = "id";
const NAME: &str = "KoronaxScan";
const ID: &str = "org.omnira.id.koronaxscan";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KoronaxScan · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/numbered.rs"]
pub mod numbered;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
