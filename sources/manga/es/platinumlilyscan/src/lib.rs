//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/platinumlilyscan (Dto.kt, Filters.kt, PlatinumLilyScan.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.platinumlilyscan";
const NAME: &str = "Platinum Lily Scan";
const LANGUAGE: &str = "es";
const SITE: &str = "https://platinumlilyscan.com";
const ORIGINS: &[&str] = &["https://platinumlilyscan.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Platinum Lily Scan.";
const MODULE: &str = "platinumlilyscan";

const CONFIG: provider::Api = provider::Api {
    routes: ["/api/series", "/api/series", "/api/series"],
    catalog: ["", "slug", "title", "coverUrl", ""],
    details: [
        "/api/series/{work}",
        "",
        "title",
        "coverUrl",
        "description",
        "author|artist",
        "status",
        "genres",
        "",
    ],
    index: [
        "/api/series/{work}",
        "/chapters",
        "id",
        "title",
        "number",
        "publishedAt",
        "",
    ],
    reader: ["/api/series/{work}", "/pages", "imageUrl", ""],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
