//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/superecchi (SuperEcchi.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.superecchi";
const NAME: &str = "Super Ecchi";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://superecchi.com";
const ORIGINS: &[&str] = &["https://superecchi.com"];
const MATURE: bool = true;
const LATEST: bool = false;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Super Ecchi.";
const MODULE: &str = "superecchi";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/index.php?pageId={page}", "", "/ajax_pesquisar.php"],
    cards: [
        ".gallery-content > div.cg, .gallery-content > div.dj, .gallery-content > div.manga, .gallery-content > div.hq, .gallery-content > div.anime, .gallery-content > div.acg",
        "h2 a.titulo-linhas@href",
        "h2 a.titulo-linhas",
        ".dj-img1 img@src",
    ],
    next: ".pagination a[href*='pageId={next}']",
    prefix: "livro.php?t=",
    info: [
        "h1",
        ".dj-img1 img@src",
        ".sinopse-completa",
        "",
        "",
        "td.relatedtags a[href^='tag.php']",
    ],
    chapters: ["a[href^='leitor.php?t=']", "@href", "", ""],
    images: ["#gerar_pdf img[src^='mangas/']", "src"],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
