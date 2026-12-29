//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/mangadar (Dto.kt, Filters.kt, MangaDar.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.mangadar";
const NAME: &str = "MangaDar";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://mangadar.com";
const ORIGINS: &[&str] = &["https://mangadar.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from MangaDar.";
const MODULE: &str = "mangadar";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/manga/page/{page}/",
        "/manga/{paged}?sort=new",
        "/manga/{paged}",
    ],
    cards: ["a[href*='/manga/']", "@href", "img@alt", "img@data-src|src"],
    next: "a.next, a[rel=next]",
    prefix: "manga/",
    info: [
        "h1",
        "meta[property='og:image']@content",
        "meta[name=description]@content",
        "",
        "",
        "a[href*='/genre/']",
    ],
    chapters: ["div[x-data]", "@x-data", "", ""],
    images: [".reader-page img", "src|data-src"],
    filters: &[
        ("sort", "الترتيب"),
        ("genre", "التصنيف"),
        ("status", "الحالة"),
        ("type", "النوع"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
