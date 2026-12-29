//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/afroditscans and lib-multisrc/uzaymanga (Apache-2.0).
const SITE: &str = "https://afroditscans.com";
const ORIGINS: &[&str] = &[
    "https://afroditscans.com",
    "https://cdn-a.efsaneler2.can.re",
];
const LANGUAGE: &str = "tr";
const NAME: &str = "Afrodit Scans";
const ID: &str = "org.omnira.tr.afroditscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Afrodit Scans · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CDN: &str = "https://cdn-a.efsaneler2.can.re";

#[path = "../../../../../templates/mihon_uzaymanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
