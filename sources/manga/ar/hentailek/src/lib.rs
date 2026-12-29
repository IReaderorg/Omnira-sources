//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/hentailek (Filters.kt, HentaiLek.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.hentailek";
const NAME: &str = "Hentai Lek";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://hentailek.com";
const ORIGINS: &[&str] = &["https://hentailek.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai Lek.";
const MODULE: &str = "hentailek";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/library?sort=popular&page={page}",
        "/library?sort=latest&page={page}",
        "/search?q={query}&page={page}",
    ],
    cards: ["a[href*='/manga/']", "@href", "h3", "img@src"],
    next: "a[rel=next]",
    prefix: "manga/",
    info: [
        "h1.h-hero",
        "img[src*=cover]@src",
        "",
        "",
        "",
        "dd a[href*=genres]",
    ],
    chapters: [
        "div.overflow-hidden a[href]",
        "@href",
        "span.min-w-0",
        "span.text-xs.text-muted",
    ],
    images: ["div.reader-page img", "src"],
    filters: &[
        ("sort", "الترتيب"),
        ("type", "النوع"),
        ("status", "الحالة"),
        ("genre", "التصنيف"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
