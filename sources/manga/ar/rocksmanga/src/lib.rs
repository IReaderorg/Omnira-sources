//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/rocksmanga (Dto.kt, Filters.kt, RocksManga.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.rocksmanga";
const NAME: &str = "Rocks Manga";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://rocksmanga.com";
const ORIGINS: &[&str] = &["https://rocksmanga.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Rocks Manga.";
const MODULE: &str = "rocksmanga";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/browse?page={page}&sort=most_viewed",
        "/browse?page={page}",
        "/browse?page={page}&search={query}",
    ],
    catalog: ["", "slug", "title", "cover_url", ""],
    details: [
        "/manga/{work}",
        "/manga",
        "title",
        "cover_url",
        "synopsis",
        "authors",
        "status",
        "genres",
        "name",
    ],
    index: [
        "/manga/{work}",
        "/chapters",
        "number",
        "title",
        "number",
        "created_at",
        "",
    ],
    reader: ["/manga/{work}/chapter/{chapter}", "/chapter/pages", ".", ""],
    filters: &[
        ("sort", "ترتيب حسب"),
        ("type", "النوع"),
        ("status", "الحالة"),
        ("genre", "التصنيفات"),
        ("genre_exclude", "استبعاد"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
