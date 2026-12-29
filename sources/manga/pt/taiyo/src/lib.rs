//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/taiyo (Taiyo.kt, TaiyoDto.kt, TaiyoFilters.kt).
#[path = "../../../../../templates/mihon_romance/submission.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.taiyo";
const NAME: &str = "Taiyō";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://taiyo.moe";
const ORIGINS: &[&str] = &["https://taiyo.moe", "https://api.taiyo.moe"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Taiyō.";
const MODULE: &str = "taiyo";

omnira_source_sdk::export_extended_source!(reader::Reader);
