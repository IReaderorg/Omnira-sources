//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/quadrinhosdesexo (Dto.kt, Filters.kt, QuadrinhosDeSexo.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.quadrinhosdesexo";
const NAME: &str = "Quadrinhos de Sexo";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://www.quadrinhosdesexo.com";
const ORIGINS: &[&str] = &["https://www.quadrinhosdesexo.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Quadrinhos de Sexo.";
const MODULE: &str = "quadrinhosdesexo";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/wp-json/wp/v2/posts?page={page}&per_page=40",
        "",
        "/wp-json/wp/v2/posts?page={page}&per_page=40",
    ],
    cards: ["", "", "", ""],
    next: "",
    prefix: "",
    info: [
        ".cn-article h1",
        "meta[property='og:image']@content",
        ".cn-texts > p",
        "",
        "",
        ".cn-links a.cat",
    ],
    chapters: [
        "",
        "",
        "",
        "meta[property='article:published_time']@content",
    ],
    images: [".cn-texts .gallery img", "src"],
    filters: &[
        ("categories[terms]", "Incluir categorias"),
        ("categories_exclude", "Excluir categorias"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
