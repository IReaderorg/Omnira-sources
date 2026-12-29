//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/it/hentaizone (Dto.kt, Filters.kt, HentaiZone.kt).
#[path = "../../../../../templates/mihon_romance/publication.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.it.hentaizone";
const NAME: &str = "Hentai Zone";
const LANGUAGE: &str = "it";
const SITE: &str = "https://hentaizone.me";
const ORIGINS: &[&str] = &["https://hentaizone.me"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai Zone.";
const MODULE: &str = "hentaizone";

const CONFIG: provider::Restrictions = provider::Restrictions {
    categories: "367,617,926,1884,920",
    tags: "418",
    classes: &[
        "category-sailor-moon",
        "category-hentai-sub-ita",
        "category-giochi-hentai",
        "category-default_post",
        "tag-fantagenitori",
    ],
};

omnira_source_sdk::export_extended_source!(reader::Reader);
