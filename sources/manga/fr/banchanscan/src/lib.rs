//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/banchanscan (BanchanScan.kt, BanchanScanDto.kt, GenreFilter.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.banchanscan";
const NAME: &str = "Banchan Scan";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://banchanscan.fr";
const ORIGINS: &[&str] = &["https://banchanscan.fr"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Banchan Scan.";
const MODULE: &str = "banchanscan";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/home-data",
        "/api/data/chapters?select=id,webtoon_id,chapter_number,season,chapter_title,published_at,created_at,uploader_name&status=eq.published&order=published_at.desc.nullslast,created_at.desc&limit=20&offset={start}",
        "/api/home-data",
    ],
    catalog: ["/webtoons", "id", "title", "cover_url", ""],
    details: [
        "/api/data/webtoons?select=*&id=eq.{work}&limit=1",
        "/0",
        "title",
        "cover_url",
        "description",
        "author|artist",
        "status",
        "genres",
        "",
    ],
    index: [
        "/api/data/chapters?select=id,webtoon_id,chapter_number,season,chapter_title,published_at,created_at,uploader_name&webtoon_id=eq.{work}&status=eq.published",
        "",
        "id",
        "chapter_title",
        "chapter_number",
        "published_at|created_at",
        "",
    ],
    reader: [
        "/api/data/chapter_pages?select=image_url,sort_order&chapter_id=eq.{chapter}&order=sort_order.asc",
        "",
        "image_url",
        "sort_order",
    ],
    filters: &[("_genres", "Genres")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
