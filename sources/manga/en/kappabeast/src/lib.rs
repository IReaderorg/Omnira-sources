//! Keiyoushi src/en/kappabeast. See NOTICE.
const SITE: &str = "https://kappabeast.com";
const ORIGINS: &[&str] = &[SITE, "https://strapi.kappabeast.com"];
const LANGUAGE: &str = "en";
const NAME: &str = "Kappa Beast";
const ID: &str = "org.omnira.en.kappabeast";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "Kappa Beast. Public comics with original page links and reviewed media hosts.";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<()>);
