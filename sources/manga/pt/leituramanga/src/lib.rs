//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/leituramanga (Dto.kt, Filters.kt, LeituraManga.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.leituramanga";
const NAME: &str = "Leitura Manga";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://leituramanga.net";
const ORIGINS: &[&str] = &[
    "https://leituramanga.net",
    "https://api.leituramanga.net",
    "https://cdn.leituramanga.net",
];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Leitura Manga.";
const MODULE: &str = "leituramanga";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.leituramanga.net/api/manga/?contentType=comic&limit=24&page={page}&sort=view",
        "https://api.leituramanga.net/api/manga/?contentType=comic&limit=24&page={page}&sort=time",
        "https://api.leituramanga.net/api/manga/?contentType=comic&limit=24&page={page}&keyword={query}",
    ],
    catalog: [
        "/data/data",
        "slug",
        "title",
        "coverImage",
        "/data/pagination/totalPage",
    ],
    details: [
        "/manga/{work}",
        "",
        "title",
        "coverImage",
        "description",
        "authors",
        "status",
        "genres",
        "name",
    ],
    index: [
        "https://api.leituramanga.net/api/chapter/get-by-manga-id?mangaId={work}&all=true",
        "/data/data",
        "chapterNumber",
        "title",
        "chapterNumber",
        "releaseDate",
        "",
    ],
    reader: [
        "/manga/{work}/chapter/{chapter}",
        "/chapter/images",
        "url",
        "",
    ],
    filters: &[
        ("genre", "Gênero"),
        ("sort", "Ordenar"),
        ("status", "Status"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
