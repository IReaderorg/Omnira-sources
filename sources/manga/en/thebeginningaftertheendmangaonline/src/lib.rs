//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/en/thebeginningaftertheendmangaonline and lib-multisrc/solomanga (Apache-2.0).
const SITE: &str = "https://w22.thebeginningaftertheendmanga.com";
const ORIGINS: &[&str] = &[
    "https://w22.thebeginningaftertheendmanga.com",
    "https://blogger.googleusercontent.com",
    "https://bp.blogspot.com",
];
const LANGUAGE: &str = "en";
const NAME: &str = "Read The Beginning After The End Manga Online";
const ID: &str = "org.omnira.en.thebeginningaftertheendmangaonline";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read The Beginning After The End Manga Online · en manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLE: &str = "The Beginning After The End";
const LINKS: &str = ".kt-svg-icon-list a";

#[path = "../../../../../templates/mihon_solomanga/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
