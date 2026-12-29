//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/mangashiina (Dto.kt, Filters.kt, MangaMukai.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.mangashiina";
const NAME: &str = "Manga Mukai";
const LANGUAGE: &str = "es";
const SITE: &str = "https://mangamukai.com";
const ORIGINS: &[&str] = &["https://mangamukai.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manga Mukai.";
const MODULE: &str = "mangashiina";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/wp-json/mangamukai/v1/catalog",
        "/wp-json/mangamukai/v1/catalog",
        "/wp-json/mangamukai/v1/catalog",
    ],
    catalog: ["/mangas", "id", "titulo", "portada", ""],
    details: [
        "/wp-json/mangamukai/v1/manga/{work}",
        "",
        "titulo",
        "portada",
        "descripcion",
        "",
        "status",
        "genres",
        "",
    ],
    index: [
        "/wp-json/mangamukai/v1/series/{work}/chapters",
        "/chapters",
        "id",
        "title",
        "chapter_number",
        "created_at",
        "",
    ],
    reader: [
        "/wp-json/mangamukai/v1/chapters/content?id={chapter}",
        "/images",
        ".",
        "",
    ],
    filters: &[
        ("_sort", "Orden (popular, latest, newest, az)"),
        ("_type", "Tipo"),
        ("_genre", "Género"),
    ],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
