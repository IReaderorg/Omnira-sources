//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/monochromecustom and lib-multisrc/monochrome (Apache-2.0).
const SITE: &str = "https://monochromecms.netlify.app";
const ORIGINS: &[&str] = &[
    "https://monochromecms.netlify.app",
    "https://api-3qnqyl7llq-lz.a.run.app",
];
const LANGUAGE: &str = "en";
const NAME: &str = "Monochrome Custom";
const ID: &str = "org.omnira.en.monochromecustom";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Monochrome Custom · en manga";
const MATURE: bool = false;
const LATEST: bool = false;
const API: &str = "https://api-3qnqyl7llq-lz.a.run.app";

#[path = "../../../../../templates/mihon_monochrome/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
