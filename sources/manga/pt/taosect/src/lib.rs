//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/taosect (TaoSect.kt, TaoSectDto.kt, TaoSectFilters.kt).
#[path = "../../../../../templates/mihon_romance/wordpress.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.taosect";
const NAME: &str = "Tao Sect";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://taosect.com";
const ORIGINS: &[&str] = &["https://taosect.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Tao Sect.";
const MODULE: &str = "taosect";

omnira_source_sdk::export_extended_source!(reader::Reader);
