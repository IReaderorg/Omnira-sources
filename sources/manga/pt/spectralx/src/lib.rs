//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/spectralx (Filters.kt, SpectralX.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.spectralx";
const NAME: &str = "SpectralX";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://spectralx.site";
const ORIGINS: &[&str] = &["https://spectralx.site"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from SpectralX.";
const MODULE: &str = "spectralx";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/biblioteca/?sort=popular&page={page}",
        "/biblioteca/?sort=lancamento&page={page}",
        "/biblioteca/?q={query}&page={page}",
    ],
    cards: [
        "a.cat-obra",
        "@href",
        ".cat-nome",
        "img:not([src*=placeholder_cover])@src",
    ],
    next: "a[rel=next]",
    prefix: "manga/",
    info: [
        "h1.ob-titulo",
        ".ob-moldura img:not([src*=placeholder_cover])@src",
        ".ob-sinopse",
        "",
        "",
        ".ob-genero",
    ],
    chapters: [
        "a.ob-cap",
        "@data-numero",
        ".chapter-number",
        "time@datetime",
    ],
    images: [".lt-img", "data-src"],
    filters: &[
        ("sort", "Ordenar"),
        ("dir", "Direção"),
        ("status", "Status"),
        ("genre", "Gênero"),
        ("sem", "Excluir"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
