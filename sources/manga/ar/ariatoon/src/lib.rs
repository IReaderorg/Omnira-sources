//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/ariatoon (AriaToon.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
pub mod api;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.ariatoon";
const NAME: &str = "AriaToon";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://ariatoon.com";
const ORIGINS: &[&str] = &["https://ariatoon.com", "https://api.ariatoon.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from AriaToon.";
const MODULE: &str = "ariatoon";

const CONFIG: api::Api = api::Api {
    routes: [
        "https://api.ariatoon.com/v1/feed/mangas/popular?page={page}&limit=20",
        "https://api.ariatoon.com/v1/mangas?page={page}&limit=20",
        "https://api.ariatoon.com/v1/mangas/search?page={page}&limit=20&search={query}",
    ],
    catalog: ["/data", "id", "title", "coverPath", "size20"],
    details: [
        "https://api.ariatoon.com/v1/mangas/{work}",
        "/data",
        "title",
        "coverPath",
        "summary",
        "author",
        "status",
        "",
        "",
    ],
    index: [
        "https://api.ariatoon.com/v1/mangas/{work}/episodes?direction=desc&publishStatus=published&limit=100&page={page}",
        "/data",
        "id",
        "title",
        "number",
        "createdAt",
        "",
    ],
    reader: [
        "https://api.ariatoon.com/v1/mangas/{work}/episodes/{chapter}",
        "/data/images",
        ".",
        "",
    ],
    filters: &[("_genre", "رقم التصنيف")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
