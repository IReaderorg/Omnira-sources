//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/pointzerotoons (Filters.kt, PointZeroToons.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.pointzerotoons";
const NAME: &str = "Point Zero Toons";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://kitsuneyako.com";
const ORIGINS: &[&str] = &["https://kitsuneyako.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Point Zero Toons.";
const MODULE: &str = "pointzerotoons";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/manga/{paged}?order=popular",
        "/manga/{paged}?order=updated",
        "/manga/{paged}?s={query}",
    ],
    cards: [
        "article.inkra-catalog-card",
        "a.inkra-catalog-card__media@href",
        "h3 a",
        "img@src",
    ],
    next: "a.next.page-numbers",
    prefix: "",
    info: [
        "h1.inkra-page-title",
        ".inkra-series-cover img@src",
        ".inkra-series-synopsis",
        "",
        "",
        "",
    ],
    chapters: [
        "article.inkra-chapter-item",
        "a.inkra-chapter-item__link@href",
        ".inkra-chapter-item__label",
        "",
    ],
    images: ["figure.inkra-reader-page img", "src"],
    filters: &[
        ("order", "Ordem (popular, updated, title)"),
        ("status", "Status"),
        ("type", "Tipo"),
        ("genre", "Gênero"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
