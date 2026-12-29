//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/aniverse (Aniverse.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.aniverse";
const NAME: &str = "Aniverse";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://aniverse.fr";
const ORIGINS: &[&str] = &["https://aniverse.fr"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Aniverse.";
const MODULE: &str = "aniverse";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/anime/search?media=manga&page={page}&pageSize=40",
        "/api/manga?page={page}",
        "/api/anime/search?media=manga&page={page}&pageSize=40&q={query}",
    ],
    catalog: ["/data", "slug", "title", "image", "aniverse"],
    details: [
        "/manga/{work}",
        "/manga",
        "title/userPreferred",
        "coverImage/large",
        "description",
        "authors|artists",
        "status",
        "genres",
        "",
    ],
    index: [
        "/manga/{work}",
        "/chapters",
        "id",
        "title",
        "number",
        "updatedAt",
        "",
    ],
    reader: ["/read/{work}/{chapter}", "/pages", "src", ""],
    filters: &[
        ("type", "Format"),
        ("status", "Statut"),
        ("genres", "Genres"),
    ],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
