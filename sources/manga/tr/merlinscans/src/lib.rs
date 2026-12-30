//! Merlin Scans. Apache-2.0. Adapted from src/tr/merlinscans and lib-multisrc/initmanga.
const SITE: &str = "https://merlintoon.net";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "tr";
const NAME: &str = "Merlin Scans";
const ID: &str = "org.omnira.tr.merlinscans";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Merlin Scans · Türkçe · Herkese açık görsel bölümler";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "seri";
const POPULAR: &str = "seri-siralamasi";
const RECENT: &str = "son-guncellenenler";
const UTC: bool = false;

#[path = "../../../../../templates/mihon_initmanga/reader.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
