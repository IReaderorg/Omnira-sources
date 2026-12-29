//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/bigsolo (BigSolo.kt, BigSoloDto.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.bigsolo";
const NAME: &str = "BigSolo";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://bigsolo.org";
const ORIGINS: &[&str] = &["https://bigsolo.org"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from BigSolo.";
const MODULE: &str = "bigsolo";

const CONFIG: provider::Api = provider::Api {
    routes: ["/data/series", "/data/series", "/data/series"],
    catalog: ["/series", "slug", "title", "cover/url_hq", ""],
    details: [
        "/data/series/{work}",
        "",
        "title",
        "cover/url_hq",
        "description",
        "author|artist",
        "status",
        "tags",
        "",
    ],
    index: ["/data/series/{work}", "/chapters", "", "title", "", "", ""],
    reader: ["/data/series/{work}/{chapter}", "/images", ".", ""],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
