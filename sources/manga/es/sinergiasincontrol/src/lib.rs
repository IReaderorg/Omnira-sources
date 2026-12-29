//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/sinergiasincontrol (Dto.kt, SinergiaSinControl.kt).
#[path = "../../../../../templates/mihon_romance/blog.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.sinergiasincontrol";
const NAME: &str = "Sinergia sin control";
const LANGUAGE: &str = "es";
const SITE: &str = "https://sinergiasincontrol.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://sinergiasincontrol.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Sinergia sin control.";
const MODULE: &str = "sinergiasincontrol";

const ART: &str = "https://blogger.googleusercontent.com/img/b/R29vZ2xl/AVvXsEhrA0-mnVtOJILu8brf7-yM0Cqc8bVCYBhPsLzNBGtgaNFQETVLlRmd6BJGPpIvZMT1TzGHaO905VEV0b-eUlB5cB_WghgTRVTrkLmLOFWS13wm_Wgl5fbTelV1CkXPW_8SpOneKnAjVMSs/s0/fred.gif";

omnira_source_sdk::export_extended_source!(reader::Reader);
