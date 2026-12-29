//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/mundohentai (Filters.kt, MundoHentai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.mundohentai";
const NAME: &str = "Mundo Hentai";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://mundohentaioficial.com";
const ORIGINS: &[&str] = &["https://mundohentaioficial.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Mundo Hentai.";
const MODULE: &str = "mundohentai";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/category/doujinshi/{paged}", "", "/?s={query}"],
    cards: [
        "div.lista > ul > li div.thumb-conteudo",
        "a@href",
        "span.thumb-titulo",
        "img.attachment-post-thumbnail@src",
    ],
    next: "ul.paginacao li.next",
    prefix: "",
    info: [
        "title",
        "div.post-capa img@src",
        "",
        "",
        "",
        "ul.post-itens li a",
    ],
    chapters: [
        "div.listaImagens div.galeriaTab",
        "@data-id",
        "div.galeriaTabTitulo",
        "",
    ],
    images: ["div.listaImagens ul.post-fotos img", "src"],
    filters: &[("_tag", "Tag")],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
