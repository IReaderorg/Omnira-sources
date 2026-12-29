//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangaar (Dto.kt, Filters.kt, MangaAR.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.mangaar";
const NAME: &str = "MangaAR";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://mangaar.com";
const ORIGINS: &[&str] = &["https://mangaar.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaAR.";
const MODULE: &str = "mangaar";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/public/trending",
        "/api/public/recent-chapters?limit=30&mode=diverse",
        "/api/public/manga?q={query}&page={page}&page_size=36",
    ],
    catalog: [
        "/manga",
        "manga_id|id",
        "manga_title|title",
        "cover_url",
        "/has_more",
    ],
    details: [
        "/api/public/manga/{work}",
        "",
        "title",
        "cover_url",
        "description_ar",
        "author|artist",
        "status_ar",
        "genre",
        "",
    ],
    index: [
        "/api/public/manga/{work}/chapters",
        "/chapters",
        "id",
        "title",
        "episode_number",
        "publish_date",
        "",
    ],
    reader: [
        "/api/chapters/by-manga/{work}/{chapter}/pages",
        "/pages",
        ".",
        "",
    ],
    filters: &[
        ("type", "النوع"),
        ("genre", "التصنيف"),
        ("status", "الحالة"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
