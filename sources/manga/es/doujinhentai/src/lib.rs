//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/doujinhentai (DoujinHentai.kt, DoujinHentaiFilters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.es.doujinhentai";
const NAME: &str = "DoujinHentai";
const LANGUAGE: &str = "es";
const SITE: &str = "https://doujinhentai.net";
const ORIGINS: &[&str] = &["https://doujinhentai.net"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from DoujinHentai.";
const MODULE: &str = "doujinhentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/lista-manga-hentai?orderby=views&page={page}",
        "/lista-manga-hentai?orderby=last&page={page}",
        "/lista-manga-hentai?search={query}&page={page}",
    ],
    cards: [
        "div.group.bg-white.rounded-2xl a.block",
        "@href",
        "h3.font-bold",
        "img@src|data-src",
    ],
    next: "a[rel=next]",
    prefix: "manga-hentai/",
    info: [
        "main#main-content h1",
        "main#main-content figure img@src",
        "main#main-content div.prose",
        "main#main-content a[href*='/artist/']",
        "main#main-content span[aria-label^=Estado]",
        "main#main-content a[rel=tag][href*='/category/'], main#main-content a[rel=tag][href*='/tag/']",
    ],
    chapters: [
        "div.flex.items-center.gap-4.p-3.mb-2.border.rounded-lg",
        "div.flex-1 a@href",
        "div.flex-1 > a.font-bold",
        "div.text-sm.text-right span.font-medium",
    ],
    images: ["div#vertical-pages-container div[data-page] img", "src"],
    filters: &[("orderby", "Orden")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
