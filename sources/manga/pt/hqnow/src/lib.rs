//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hqnow (HQNow.kt, HQNowDto.kt).
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
#[path = "../../../../../templates/mihon_romance/submission.rs"]
mod submission;

const ID: &str = "org.omnira.pt.hqnow";
const NAME: &str = "HQ Now!";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://www.hq-now.com";
const ORIGINS: &[&str] = &["https://www.hq-now.com", "https://admin.hq-now.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HQ Now!.";
const MODULE: &str = "hqnow";

omnira_source_sdk::export_extended_source!(reader::Reader);
