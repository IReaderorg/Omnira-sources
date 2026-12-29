//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/hqdesexo (CategoryFilter.kt, HqDeSexo.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.hqdesexo";
const NAME: &str = "HQ de Sexo";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://www.hqdesexo.com";
const ORIGINS: &[&str] = &["https://www.hqdesexo.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from HQ de Sexo.";
const MODULE: &str = "hqdesexo";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/topviews/", "/{page}/", "/pesquisa/?q={query}&pg={page}"],
    cards: [
        ".listamaster .thumb",
        "h3.titulo a[href$='.html']@href",
        "h3.titulo a",
        ".img img@src",
    ],
    next: ".paginacao li.current + li > a",
    prefix: "",
    info: [
        ".descpost h2",
        "article.post img.full@src",
        ".descpost > p",
        "",
        "",
        "#breadcrumbs a[href*='/categoria/']",
    ],
    chapters: ["", "", "", ".datapost"],
    images: ["article.post img.full", "src"],
    filters: &[("_category", "Categoria")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
