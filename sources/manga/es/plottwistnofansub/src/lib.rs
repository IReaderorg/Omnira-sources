//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/plottwistnofansub (Dto.kt, PlotTwistNoFansub.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.plottwistnofansub";
const NAME: &str = "Plot Twist No Fansub";
const LANGUAGE: &str = "es";
const SITE: &str = "https://plotnofansub.com";
const ORIGINS: &[&str] = &["https://plotnofansub.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Plot Twist No Fansub.";
const MODULE: &str = "plottwistnofansub";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/biblioteca3/{paged}?m_orderby=trending",
        "/biblioteca3/{paged}?m_orderby=latest3",
        "/{paged}?s={query}&post_type=wp-manga",
    ],
    cards: [
        "div.manga-grid-v2 figure",
        "a[href]@href",
        "a[href]@title",
        "img@data-src|src",
    ],
    next: "a.next.page-numbers, a.next",
    prefix: "",
    info: [
        "h1.mn-detail-title, .post-title h1",
        ".mn-detail-cover-frame img, .summary_image img@data-src|src",
        ".mn-detail-synopsis, .summary__content",
        ".author-content a",
        ".mn-detail-pill-value",
        ".mn-detail-genres-desktop a, .genres-content a",
    ],
    chapters: [
        "a.mn-detail-chapter-item",
        "@href",
        ".mn-detail-chapter-name",
        ".mn-detail-chapter-date",
    ],
    images: ["img.wp-manga-chapter-img", "data-src|src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
