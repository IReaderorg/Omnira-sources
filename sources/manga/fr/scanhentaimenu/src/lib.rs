//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/scanhentaimenu (Dto.kt, Filters.kt, XManga.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.scanhentaimenu";
const NAME: &str = "X-Manga";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://x-manga.org";
const ORIGINS: &[&str] = &["https://x-manga.org", "https://reader.hentai.gifts"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from X-Manga.";
const MODULE: &str = "scanhentaimenu";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/mangas?page={page}&sort=views",
        "/api/mangas?page={page}&sort=latest",
        "/api/mangas?page={page}&search={query}",
    ],
    catalog: [
        "/mangas",
        "slug",
        "title",
        "coverPath",
        "/pagination/totalPages",
    ],
    details: [
        "/api/mangas/{work}",
        "/manga",
        "title",
        "coverPath",
        "description",
        "authors|artists",
        "status",
        "genres",
        "name",
    ],
    index: [
        "/api/mangas/{work}",
        "/manga/chapters",
        "id",
        "title",
        "chapterNumber",
        "publishedAt",
        "",
    ],
    reader: [
        "/api/mangas/read/{chapter}",
        "/chapter/pages",
        "filePath",
        "",
    ],
    filters: &[
        ("sort", "Tri"),
        ("format", "Format"),
        ("status", "Statut"),
        ("genre", "Genre"),
        ("tag", "Tag"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
