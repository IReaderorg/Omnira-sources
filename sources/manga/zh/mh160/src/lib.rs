//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/zh/mh160 (Apache-2.0).
const SITE: &str = "https://www.mh160mh.com";
const ORIGINS: &[&str] = &[
    "https://www.mh160mh.com",
    "https://m.mh160mh.com",
    "https://mhpic6.tgmhfc.uk",
    "https://mhpic5er.tgmhfc.uk",
    "https://mhpic789-5.tgmhfc.uk",
    "https://mhpic7fr.tgmhfc.uk",
    "https://mhpicwt.tgmhfc.uk",
    "https://mhpicwx.tgmhfc.uk",
];
const LANGUAGE: &str = "zh";
const NAME: &str = "漫画160";
const ID: &str = "org.omnira.zh.mh160";
const KIND: &str = "manhua";
const DESCRIPTION: &str = "漫画160 · zh manhua";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_regional/text64.rs"]
mod text64;

omnira_source_sdk::export_extended_source!(reader::Reader);
