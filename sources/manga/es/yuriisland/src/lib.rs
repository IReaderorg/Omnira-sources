//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/yuriisland (Dto.kt, Filters.kt, YuriIsland.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.yuriisland";
const NAME: &str = "YuriIsland";
const LANGUAGE: &str = "es";
const SITE: &str = "https://yuri-island.com";
const ORIGINS: &[&str] = &["https://yuri-island.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from YuriIsland.";
const MODULE: &str = "yuriisland";

const CONFIG: provider::Api = provider::Api {
    routes: ["/api/library", "/api/library", "/api/library"],
    catalog: ["/works", "id", "title", "coverId", ""],
    details: [
        "/api/library",
        "",
        "title",
        "coverId",
        "description",
        "author",
        "status",
        "genres",
        "",
    ],
    index: [
        "/api/library",
        "/chapters",
        "id",
        "title",
        "number",
        "updated",
        "",
    ],
    reader: ["/api/library", "/pages", ".", ""],
    filters: &[
        ("_status", "Estado"),
        ("_genre", "Género"),
        ("_sort", "Orden (popular, latest, title)"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
