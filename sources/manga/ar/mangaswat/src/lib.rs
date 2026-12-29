//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangaswat (Dto.kt, Filters.kt, MangaSwat.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.mangaswat";
const NAME: &str = "MangaSwat";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://meshmanga.com";
const ORIGINS: &[&str] = &["https://meshmanga.com", "https://appswat.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaSwat.";
const MODULE: &str = "mangaswat";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://appswat.com/v2/api/v2/series/?order_by=-followers_count&page_size=100&page={page}",
        "https://appswat.com/v2/api/v2/series/releases/?page_size=100&page={page}",
        "https://appswat.com/v2/api/v2/series/?search={query}&page_size=100&page={page}",
    ],
    catalog: ["/results", "id|serie_id", "title", "poster/medium", "next"],
    details: [
        "https://appswat.com/v2/api/v2/series/{work}/",
        "",
        "title",
        "poster/medium",
        "story",
        "author/name|artist/name",
        "status/id",
        "genres",
        "name",
    ],
    index: [
        "https://appswat.com/v2/api/v2/series/{work}/chapters/?order_by=-order&page_size=200&page={page}",
        "/results",
        "id",
        "chapter",
        "chapter",
        "created_at",
        "next",
    ],
    reader: [
        "https://appswat.com/v2/api/v2/chapters/{chapter}/",
        "/images",
        "image",
        "order",
    ],
    filters: &[("order_by", "ترتيب"), ("genres", "التصنيف")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
