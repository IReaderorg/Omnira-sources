//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hentaiyaoi (Filters.kt, HentaiYaoi.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.hentaiyaoi";
const NAME: &str = "Hentai Yaoi";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://hentaiyaoi.net";
const ORIGINS: &[&str] = &["https://hentaiyaoi.net"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai Yaoi.";
const MODULE: &str = "hentaiyaoi";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/{paged}", "", "/{paged}?s={query}"],
    cards: [
        ".lista .thumb-conteudo > a[href]",
        "@href",
        ".thumb-titulo",
        "img@src",
    ],
    next: "ul.paginacao li.next",
    prefix: "",
    info: [
        "h1.post-titulo",
        ".post-capa img@src",
        ".post-texto > p",
        "",
        "",
        "ul.post-itens > li a",
    ],
    chapters: [
        "",
        "",
        "",
        "meta[property='article:published_time']@content",
    ],
    images: ["ul.post-fotos img", "src"],
    filters: &[("_category", "Categoria"), ("tag", "Tag")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
