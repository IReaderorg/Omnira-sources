//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/mangaflix (Dto.kt, Filters.kt, MangaFlix.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.mangaflix";
const NAME: &str = "Manga Flix";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://mangaflix.net";
const ORIGINS: &[&str] = &["https://mangaflix.net", "https://api.mangaflix.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Manga Flix.";
const MODULE: &str = "mangaflix";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.mangaflix.net/v1/browse",
        "https://api.mangaflix.net/v1/latest-releases?selected_language=pt-br",
        "https://api.mangaflix.net/v1/search/mangas?query={query}&selected_language=pt-br",
    ],
    catalog: ["/data", "_id", "name", "poster/default_url", ""],
    details: [
        "https://api.mangaflix.net/v1/mangas/{work}",
        "/data",
        "name",
        "poster/default_url",
        "description",
        "chapters/0/owners/0/name",
        "",
        "genres",
        "name",
    ],
    index: [
        "https://api.mangaflix.net/v1/mangas/{work}",
        "/data/chapters",
        "_id",
        "name",
        "number",
        "iso_date",
        "",
    ],
    reader: [
        "https://api.mangaflix.net/v1/chapters/{chapter}?selected_language=pt-br",
        "/data/images",
        "default_url",
        "",
    ],
    filters: &[("_genre", "Gênero (ID)")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
