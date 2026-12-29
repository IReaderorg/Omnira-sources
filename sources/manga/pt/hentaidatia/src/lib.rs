//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hentaidatia (Dto.kt, Filters.kt, HentaiDaTia.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.hentaidatia";
const NAME: &str = "Hentai da Tia";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://hentaidatia.com";
const ORIGINS: &[&str] = &["https://hentaidatia.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai da Tia.";
const MODULE: &str = "hentaidatia";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/", "/{paged}", "/{paged}?s={query}"],
    cards: [
        ".lista .thumb-conteudo > a[href]",
        "@href",
        ".thumb-titulo",
        "img@data-src|src",
    ],
    next: "ul.paginacao li.next",
    prefix: "",
    info: [
        "h1.post-titulo",
        ".post-capa img@data-src|src",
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
    images: ["ul.post-fotos img", "data-src|src"],
    filters: &[("tag", "Tag"), ("parodia", "Paródia")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
