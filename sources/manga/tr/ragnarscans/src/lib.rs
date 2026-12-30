//! Ragnar Scans. Apache-2.0. Adapted from src/tr/ragnarscans and lib-multisrc/initmanga.
const SITE: &str = "https://ragnarscans2.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "tr";
const NAME: &str = "Ragnar Scans";
const ID: &str = "org.omnira.tr.ragnarscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ragnar Scans · Türkçe · Herkese açık görsel bölümler";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "manga";
const POPULAR: &str = "webtoon-siralamasi";
const RECENT: &str = "son-guncellemeler";
const UTC: bool = false;

#[path = "../../../../../templates/mihon_initmanga/reader.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
