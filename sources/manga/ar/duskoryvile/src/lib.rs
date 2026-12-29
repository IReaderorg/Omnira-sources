//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/duskoryvile (Duskoryvile.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.ar.duskoryvile";
const NAME: &str = "Duskoryvile";
const LANGUAGE: &str = "ar";
const SITE: &str = "https://duskoryvile.com";
const ORIGINS: &[&str] = &["https://duskoryvile.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Duskoryvile.";
const MODULE: &str = "duskoryvile";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/series-list/", "", "/search/?q={query}"],
    cards: [
        ".dap-series-grid a[href*='series_id=']",
        "@href",
        "div[style*='font-weight']",
        "img@src",
    ],
    next: "",
    prefix: "series-page/?series_id=",
    info: [
        ".dk-series-hero h2",
        ".dk-series-hero-img img@src",
        ".dk-series-hero div[style*='line-height:1.5']",
        "",
        "",
        "",
    ],
    chapters: [
        " .dk-ch-grid a.dk-ch-card",
        "@href",
        ".dk-ch-title",
        ".dk-ch-date",
    ],
    images: [".dap-pages img.dap-page", "data-src|src"],
    filters: &[],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
