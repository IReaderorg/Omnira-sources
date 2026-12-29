//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/bakai (Bakai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.bakai";
const NAME: &str = "Bakai";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://bakai.org";
const ORIGINS: &[&str] = &["https://bakai.org"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Bakai.";
const MODULE: &str = "bakai";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/",
        "/home/{paged}",
        "/search/?q={query}&page={page}&quick=1&type=cms_records1&search_and_or=and&sortby=relevancy",
    ],
    cards: [
        "[data-blockid^=app_tools_taMostViewedRecords] [id$=_week_panel] li.ipsData__item",
        "a.ipsLinkPanel@href",
        ".ipsData__image img@alt",
        ".ipsData__image img@src",
    ],
    next: "li.ipsPagination__next:not(.ipsPagination__inactive) > a",
    prefix: "",
    info: [
        "h1",
        ".mangaInfoBox__cover img@src",
        "article:not(.ipsEntry) div[data-role=commentContent]",
        "",
        "",
        ".mangaGenres__item a",
    ],
    chapters: ["", "", "", "time@datetime"],
    images: ["img[class*=Reader]", "data-src|src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
