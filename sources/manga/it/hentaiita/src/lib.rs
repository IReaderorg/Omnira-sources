//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/it/hentaiita (Dto.kt, Filters.kt, HentaiIta.kt).
#[path = "../../../../../templates/mihon_romance/publication.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.it.hentaiita";
const NAME: &str = "Hentai ITA";
const LANGUAGE: &str = "it";
const SITE: &str = "https://hentai-ita.net";
const ORIGINS: &[&str] = &["https://hentai-ita.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai ITA.";
const MODULE: &str = "hentaiita";

const CONFIG: provider::Restrictions = provider::Restrictions {
    categories: "145,146,204,368,58,409,332,67,181,53,442,315,317",
    tags: "",
    classes: &[
        "category-sailor-moon",
        "category-sailor-jupiter",
        "category-sailor-mercury",
        "category-sailor-venus",
        "category-due-fantagenitori",
        "category-boruto",
        "category-doraemon",
        "category-ben-ten",
        "category-gravity-falls",
        "category-giochi-porno",
        "category-gameplay",
        "category-video-sub-ita",
        "category-mobile",
    ],
};

omnira_source_sdk::export_extended_source!(reader::Reader);
