//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/horahentai (Filters.kt, HoraHentai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.horahentai";
const NAME: &str = "Hora Hentai";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://horahentai.com";
const ORIGINS: &[&str] = &["https://horahentai.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Hora Hentai.";
const MODULE: &str = "horahentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/popular/{paged}", "/{paged}", "/{paged}?s={query}"],
    cards: [
        ".lista li.novo-card-item a.novo-card-link-img",
        "@href",
        "@title",
        "img@src",
    ],
    next: "ul.paginacao li.next a",
    prefix: "",
    info: [
        "h1.post-titulo",
        ".post-capa img@src",
        "h1.post-titulo + .form-group",
        "",
        "",
        "ul.post-itens a[href*='/category/'] .postTagNome, ul.post-itens a[href*='/tag/'] .postTagNome",
    ],
    chapters: [
        "div.galeriaTabItem",
        "div.galeriaConteudo[id^='galeria-']@id",
        ".galeriaTabTitulo",
        "meta[property='article:published_time']@content",
    ],
    images: ["ul.post-fotos li img", "data-src|src"],
    filters: &[("_category", "Categoria"), ("_tag", "Tag")],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
