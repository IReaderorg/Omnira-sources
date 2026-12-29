//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangatuk (Dto.kt, MangaTuk.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.mangatuk";
const NAME: &str = "MangaTuk";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://mangatuk.com";
const ORIGINS: &[&str] = &["https://mangatuk.com", "https://api.mangatuk.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaTuk.";
const MODULE: &str = "mangatuk";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.mangatuk.com/api/catalog/search?sort=popular&limit=30&offset={offset30}",
        "https://api.mangatuk.com/api/catalog/search?sort=latest_updates&limit=30&offset={offset30}",
        "https://api.mangatuk.com/api/catalog/search?q={query}&limit=30&offset={offset30}",
    ],
    catalog: ["/data", "id", "title", "coverImage", "total/30"],
    details: [
        "https://api.mangatuk.com/api/catalog/series/{work}",
        "",
        "title",
        "coverImage",
        "description",
        "author",
        "status",
        "genres",
        "name",
    ],
    index: [
        "https://api.mangatuk.com/api/catalog/series/{work}",
        "/chapters",
        "id",
        "title",
        "number",
        "publishedAt",
        "",
    ],
    reader: [
        "https://api.mangatuk.com/api/catalog/chapters/{chapter}/pages",
        "",
        "imageUrl",
        "",
    ],
    filters: &[("sort", "الترتيب"), ("status", "الحالة")],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
