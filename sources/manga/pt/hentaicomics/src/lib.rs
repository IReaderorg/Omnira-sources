//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hentaicomics (HentaiComics.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.hentaicomics";
const NAME: &str = "Hentai Comics";
const LANGUAGE: &str = "pt";
const SITE: &str = "https://hentaicomics.biz";
const ORIGINS: &[&str] = &["https://hentaicomics.biz"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai Comics.";
const MODULE: &str = "hentaicomics";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/top-hentais/", "/{paged}", "/search/{query}/{paged}"],
    cards: ["div.post", "a[href]@href", "a[href]@title", "img@src"],
    next: "a[href*='/page/{next}/']",
    prefix: "",
    info: [
        "h1.post-title",
        "div.single-post img[src*='/wp-content/uploads/']@src",
        "",
        "",
        "",
        "div.video-category a[rel~=tag]",
    ],
    chapters: ["", "", "", ""],
    images: ["div.single-post img[src*='/wp-content/uploads/']", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
