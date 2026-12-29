//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/lapkzone (Dto.kt, Filters.kt, Lapkzone.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.lapkzone";
const NAME: &str = "Lapkzone";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://lapkzone.com";
const ORIGINS: &[&str] = &["https://lapkzone.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Lapkzone.";
const MODULE: &str = "lapkzone";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/mais-vistos/{paged}",
        "/wp-json/wp/v2/posts?page={page}&per_page=40&sticky=false",
        "/wp-json/wp/v2/posts?page={page}&per_page=40&sticky=false",
    ],
    cards: [
        ".lista .thumb-conteudo > a",
        "@href",
        ".thumb-titulo",
        "img@src",
    ],
    next: ".paginacao .next a",
    prefix: "",
    info: [
        "#lapk-post-title",
        "meta[property='og:image']@content",
        ".lapk-post-intro p",
        "",
        "",
        ".lapk-post-terms a",
    ],
    chapters: ["", "", "", ".lapk-post-published time@datetime"],
    images: [".post-texto img", "src"],
    filters: &[
        ("categories[terms]", "Incluir categorias"),
        ("categories_exclude", "Excluir categorias"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
