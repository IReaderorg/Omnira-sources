//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/bendezomnihero (BenDezOmniHero.kt, Dto.kt).
#[path = "../../../../../templates/mihon_romance/blog.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.bendezomnihero";
const NAME: &str = "BenDezOmniHero";
const LANGUAGE: &str = "pt";
const SITE: &str = "https://bendezomnihero.blogspot.com";
const ORIGINS: &[&str] = &[
    "https://bendezomnihero.blogspot.com",
    "https://blogger.googleusercontent.com",
];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from BenDezOmniHero.";
const MODULE: &str = "bendezomnihero";

const ART: &str = "";

omnira_source_sdk::export_extended_source!(reader::Reader);
