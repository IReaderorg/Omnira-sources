//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/taimumangas (Dto.kt, Filters.kt, TaimuMangas.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.taimumangas";
const NAME: &str = "TaimuMangas";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://beta.taimumangas.com";
const ORIGINS: &[&str] = &[
    "https://beta.taimumangas.com",
    "https://api.taimumangas.com",
];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from TaimuMangas.";
const MODULE: &str = "taimumangas";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.taimumangas.com/api/v1/reader/library?page={page}&per_page=24&adult=true&sort=rating&order=desc",
        "https://api.taimumangas.com/api/v1/reader/updates?page={page}&per_page=24&adult_mode=true",
        "https://api.taimumangas.com/api/v1/reader/library?page={page}&per_page=24&adult=true&q={query}",
    ],
    catalog: [
        "/items",
        "series_identifier|identifier",
        "series_title|title",
        "series_cover|cover",
        "taimu",
    ],
    details: [
        "https://api.taimumangas.com/api/v1/reader/series/{work}",
        "",
        "title",
        "cover",
        "synopsis",
        "authors|artists",
        "status",
        "genres",
        "name",
    ],
    index: [
        "https://api.taimumangas.com/api/v1/reader/series/{work}/chapters?page={page}&per_page=100&order=desc",
        "/items",
        "identifier",
        "",
        "number",
        "published_at",
        "/has_more",
    ],
    reader: [
        "https://api.taimumangas.com/api/v1/reader/chapters/{chapter}?adult=true",
        "/pages",
        "url",
        "number",
    ],
    filters: &[("sort", "Ordem"), ("genres", "Gêneros")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
