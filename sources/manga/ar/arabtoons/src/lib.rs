//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/arabtoons (ArabToons.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
pub mod api;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.arabtoons";
const NAME: &str = "Arab Toons";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://arabtoons.net";
const ORIGINS: &[&str] = &["https://arabtoons.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Arab Toons.";
const MODULE: &str = "arabtoons";

const CONFIG: api::Api = api::Api {
    routes: [
        "/api/browse?page={page}&sort=views_count",
        "/api/browse?page={page}",
        "/api/browse?page={page}&keyword={query}",
    ],
    catalog: [
        "/data/items",
        "slug",
        "title",
        "cover",
        "/data/pagination/hasNextPage",
    ],
    details: [
        "/api/manga/{work}",
        "/data/mangaDetails",
        "title",
        "cover",
        "description",
        "author|artist",
        "status",
        "genres",
        "name",
    ],
    index: [
        "/api/manga/{work}/chapters",
        "/data/items",
        "slug",
        "title",
        "number",
        "date",
        "",
    ],
    reader: ["/api/manga/{work}/{chapter}", "/data/images", "name", ""],
    filters: &[
        ("sort", "الترتيب"),
        ("direction", "الاتجاه"),
        ("genres", "التصنيفات"),
        ("genres_ex", "استثناء"),
        ("genres_mode", "مطابقة التصنيفات"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
