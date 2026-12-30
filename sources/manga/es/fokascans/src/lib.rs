//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/fokascans (Dto.kt, FokaScans.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.fokascans";
const NAME: &str = "FokaScans";
const LANGUAGE: &str = "es";
const SITE: &str = "https://fokascans.pages.dev";
const ORIGINS: &[&str] = &[
    "https://fokascans.pages.dev",
    "https://fokascans-api.themadrefoka.workers.dev",
];
const MATURE: bool = false;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from FokaScans.";
const MODULE: &str = "fokascans";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://fokascans-api.themadrefoka.workers.dev/",
        "",
        "https://fokascans-api.themadrefoka.workers.dev/",
    ],
    catalog: ["/library", "id", "title", "cover", ""],
    details: [
        "https://fokascans-api.themadrefoka.workers.dev/",
        "",
        "title",
        "cover",
        "synopsis",
        "",
        "status",
        "tags",
        "",
    ],
    index: [
        "https://fokascans-api.themadrefoka.workers.dev/",
        "/chapters",
        "id",
        "title",
        "number",
        "releasedAt",
        "",
    ],
    reader: [
        "https://fokascans-api.themadrefoka.workers.dev/",
        "/pages",
        ".",
        "",
    ],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
