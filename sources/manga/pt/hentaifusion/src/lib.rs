//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hentaifusion (GenreFilter.kt, HentaiFusion.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.hentaifusion";
const NAME: &str = "Hentai Fusion";
const LANGUAGE: &str = "pt";
const SITE: &str = "https://hentaifusion.me";
const ORIGINS: &[&str] = &["https://hentaifusion.me"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hentai Fusion.";
const MODULE: &str = "hentaifusion";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/{paged}", "", "/?s={query}"],
    cards: [
        "div.lista > ul > li",
        "div.thumb-conteudo > a@href",
        "div.thumb-conteudo > a@title",
        "div.thumb-conteudo > a img@src",
    ],
    next: "",
    prefix: "",
    info: [
        "h1.post-titulo",
        "div.post-capa img@src",
        "div.post-texto p",
        "",
        "",
        "ul.post-itens a[href*='/category/'], ul.post-itens a[href*='/tag/']",
    ],
    chapters: [
        "",
        "",
        "",
        "meta[property='article:published_time']@content",
    ],
    images: ["ul.post-fotos > li > img", "data-src|src"],
    filters: &[("_category", "Categoria")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
