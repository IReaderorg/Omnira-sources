//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/blitztoons (BlitzToons.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.blitztoons";
const NAME: &str = "Blitz Toons";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://blitztoons.com";
const ORIGINS: &[&str] = &["https://blitztoons.com"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Blitz Toons.";
const MODULE: &str = "blitztoons";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/obras?ordem=populares&p={page}",
        "/obras?ordem=recentes&p={page}",
        "/obras?q={query}&p={page}",
    ],
    cards: [
        "article.card",
        ".card-title a@href",
        ".card-title a",
        ".card-cover img@src",
    ],
    next: "",
    prefix: "obra/",
    info: [
        ".sbanner-txt h1",
        "img.sbanner-cover@src",
        ".syn",
        "",
        "",
        ".sgenres span",
    ],
    chapters: [
        "ul.chaplist li.chap",
        "a.chap-alvo@href",
        "a.chap-alvo .chap-nome",
        "time[datetime]@datetime",
    ],
    images: ["img.page", "src"],
    filters: &[("ordem", "Ordem"), ("genero", "Gênero")],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
