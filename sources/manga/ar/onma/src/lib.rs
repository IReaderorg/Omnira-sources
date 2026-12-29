//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ar/onma and lib-multisrc/mmrcms (Apache-2.0).
const SITE: &str = "https://www.onma.me";
const ORIGINS: &[&str] = &["https://www.onma.me"];
const LANGUAGE: &str = "ar";
const NAME: &str = "مانجا اون لاين";
const ID: &str = "org.omnira.ar.onma";
const KIND: &str = "manga";
const DESCRIPTION: &str = "مانجا اون لاين · ar manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PROFILE: &str = "onma";

#[path = "../../../../../templates/mihon_mmrcms/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
