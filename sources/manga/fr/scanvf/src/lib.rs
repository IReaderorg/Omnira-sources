//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/fr/scanvf and lib-multisrc/mmrcms (Apache-2.0).
const SITE: &str = "https://www.scan-vf.net";
const ORIGINS: &[&str] = &["https://www.scan-vf.net"];
const LANGUAGE: &str = "fr";
const NAME: &str = "Scan VF";
const ID: &str = "org.omnira.fr.scanvf";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Scan VF · fr manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PROFILE: &str = "scanvf";

#[path = "../../../../../templates/mihon_mmrcms/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
