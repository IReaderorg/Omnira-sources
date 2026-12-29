//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/hentaizonebeta (Dto.kt, Filters.kt, HentaiZoneBeta.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.hentaizonebeta";
const NAME: &str = "HentaiZone (Beta)";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://beta.hentaizone.xyz";
const ORIGINS: &[&str] = &["https://beta.hentaizone.xyz"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HentaiZone (Beta).";
const MODULE: &str = "hentaizonebeta";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/v1/manga/search?limit=24&orderby=views&order=desc",
        "/api/v1/manga/search?limit=24&orderby=latest&order=desc",
        "/api/v1/manga/search?limit=24&order=desc",
    ],
    catalog: [
        "/manga",
        "permalink|id",
        "title",
        "thumbnail",
        "/has_next_page",
    ],
    details: [
        "/api/v1/manga/single/{work}",
        "",
        "title",
        "cover_image|banner_image",
        "content",
        "authors|artists",
        "status",
        "genres",
        "name",
    ],
    index: [
        "/api/v1/manga/single/{work}",
        "/chapters",
        "chapter_slug",
        "name",
        "chapter_number",
        "date",
        "",
    ],
    reader: ["/api/v1/chapters/{work}/{chapter}", "/images", "url", ""],
    filters: &[
        ("orderby", "Trier"),
        ("types", "Type"),
        ("genres", "Genres"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
