//! Adapted from Keiyoushi extensions-source@79b9d04891 src/tr/ucracizgiroman (Apache-2.0).
const SITE: &str = "https://www.ucracizgiroman.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "tr";
const NAME: &str = "Ücra Çizgi Roman";
const ID: &str = "org.omnira.tr.ucracizgiroman";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ücra Çizgi Roman · Türkçe · Yalnızca görsel sayfalar";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
