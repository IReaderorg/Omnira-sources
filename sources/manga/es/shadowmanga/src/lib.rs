//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/shadowmanga (Dto.kt, Filters.kt, ImageFallbackInterceptor.kt, ShadowManga.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.shadowmanga";
const NAME: &str = "Shadow Manga";
const LANGUAGE: &str = "es";
const SITE: &str = "https://shademanga.com";
const ORIGINS: &[&str] = &[
    "https://shademanga.com",
    "https://media.shademanga.com",
    "https://cdn.shademanga.com",
];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Shadow Manga.";
const MODULE: &str = "shadowmanga";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/series-locales/popular",
        "/api/series-locales/capitulos/recientes?page={page}&pageSize=24",
        "/api/series-locales/search-candidates?q={query}&includeAdult=false&showSinPortada=false&take=120",
    ],
    catalog: ["", "id", "titulo", "portadaUrl", "/totalPages"],
    details: [
        "/api/series-locales/{work}",
        "",
        "titulo",
        "portadaUrl",
        "descripcion",
        "autor",
        "estado",
        "generos",
        "",
    ],
    index: [
        "/api/series-locales/{work}",
        "/capitulos",
        "id",
        "titulo",
        "numeroCapitulo",
        "fechaSubida",
        "",
    ],
    reader: [
        "/api/series-locales/{work}/capitulos/{chapter}/paginas",
        "/paginas",
        ".",
        "",
    ],
    filters: &[("tags", "Género"), ("_exclude", "Excluir")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
