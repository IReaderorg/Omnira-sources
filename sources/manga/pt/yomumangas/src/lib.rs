//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/yomumangas (Dto.kt, Filters.kt, YomuMangas.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.yomumangas";
const NAME: &str = "Yomu Mangás";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://yomumangas.com";
const ORIGINS: &[&str] = &[
    "https://yomumangas.com",
    "https://api.yomumangas.com",
    "https://b2.yomumangas.com",
];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Yomu Mangás.";
const MODULE: &str = "yomumangas";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.yomumangas.com/search/medias?page={page}",
        "https://api.yomumangas.com/home/updates?page={page}",
        "https://api.yomumangas.com/search/medias?page={page}&q={query}",
    ],
    catalog: ["/mangas", "id", "title", "cover", "yomu"],
    details: [
        "https://api.yomumangas.com/mangas/{work}",
        "/manga",
        "title",
        "cover",
        "description",
        "authors",
        "status",
        "genres",
        "name",
    ],
    index: [
        "https://api.yomumangas.com/mangas/{work}/chapters",
        "/chapters",
        "chapter",
        "title",
        "chapter",
        "uploaded_at",
        "",
    ],
    reader: ["/mangas/{work}", "/chapters", ".", ""],
    filters: &[
        ("type", "Tipo"),
        ("status", "Status"),
        ("genres", "Gêneros"),
        ("tags", "Tags"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
