//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/astralmanga (AstralManga.kt, AstralMangaDto.kt, AstralMangaFilter.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.astralmanga";
const NAME: &str = "Astral-Manga";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://astral-manga.fr";
const ORIGINS: &[&str] = &["https://astral-manga.fr", "https://cdn.astral-manga.fr"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Astral-Manga.";
const MODULE: &str = "astralmanga";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/mangas?page={page}&pageSize=12&sortBy=note&sortOrder=desc",
        "/",
        "/api/mangas?page={page}&pageSize=12&query={query}",
    ],
    catalog: ["/mangas", "urlId", "title", "cover/image/link", "astral"],
    details: [
        "/manga/{work}",
        "",
        "title",
        "cover/image/link",
        "description",
        "authors|artists",
        "status",
        "genres",
        "name",
    ],
    index: [
        "/manga/{work}",
        "/chapters",
        "id",
        "name",
        "orderId",
        "publishDate",
        "",
    ],
    reader: ["/manga/{work}/chapter/{chapter}", "", "link", "orderId"],
    filters: &[("sortBy", "Trier par"), ("sortOrder", "Sens")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
