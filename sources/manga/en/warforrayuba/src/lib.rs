//! Keiyoushi src/en/warforrayuba. See NOTICE.
const SITE: &str = "https://raw.githubusercontent.com";
const ORIGINS: &[&str] = &[SITE, "https://api.github.com", "https://cubari.moe"];
const LANGUAGE: &str = "en";
const NAME: &str = "War For Rayuba";
const ID: &str = "org.omnira.en.warforrayuba";
const KIND: &str = "manga";
const DESCRIPTION: &str = "War For Rayuba. Public WarMap rounds and reviewed image hosts.";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<()>);
