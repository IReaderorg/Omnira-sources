//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/comicsgate (ComicsGate.kt, Dto.kt).
#[path = "../../../../../templates/mihon_regional/reader.rs"]
mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;
mod provider;

const ID: &str = "org.omnira.ar.comicsgate";
const NAME: &str = "ComicsGate";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://www.comicsgate.net";
const ORIGINS: &[&str] = &["https://www.comicsgate.net"];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from ComicsGate.";
const MODULE: &str = "comicsgate";

omnira_source_sdk::export_extended_source!(reader::Reader);
