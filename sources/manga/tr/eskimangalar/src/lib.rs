//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/eskimangalar and lib-multisrc/uzaymanga (Apache-2.0).
const SITE: &str = "https://eskimangalar.com";
const ORIGINS: &[&str] = &[
    "https://eskimangalar.com",
    "https://cdn-es.efsanelerden.men",
];
const LANGUAGE: &str = "tr";
const NAME: &str = "Eski Mangalar";
const ID: &str = "org.omnira.tr.eskimangalar";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Eski Mangalar · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const CDN: &str = "https://cdn-es.efsanelerden.men";

#[path = "../../../../../templates/mihon_uzaymanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
