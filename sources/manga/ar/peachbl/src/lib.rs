//! Apache-2.0. Adapted from Keiyoushi src/ar/peachbl. See NOTICE.
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
pub mod shared;

const ID: &str = "org.omnira.ar.peachbl";
const NAME: &str = "Peach BL";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://peach-bl.com";
const ORIGINS: &[&str] = &[SITE];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "ويبتون ومانغا بالعربية على Peach BL.";

omnira_source_sdk::export_extended_source!(reader::Reader);
