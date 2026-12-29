//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/montetai (Filters.kt, MonteTai.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.montetai";
const NAME: &str = "Monte Tai";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://montetaiscanlator.xyz";
const ORIGINS: &[&str] = &["https://montetaiscanlator.xyz"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Monte Tai.";
const MODULE: &str = "montetai";

const CONFIG: provider::Layout = provider::Layout {
    routes: ["/obras/?mt_sort=views", "/obras/?mt_sort=latest", "/obras/"],
    cards: ["article.mtv-card", "a@href", "h3", "img@src"],
    next: ".mtv-pagination span + a",
    prefix: "obra/",
    info: [
        "#mtv-work-title",
        "img.mtv-work-cover@src",
        ".mtv-work-synopsis-copy",
        "",
        ".mtv-work-copy .mtv-status",
        "",
    ],
    chapters: [
        "a.mtv-chapter",
        "@href",
        ".mtv-chapter-title",
        "time@datetime",
    ],
    images: [".mtv-reader-pages img", "src"],
    filters: &[(
        "options",
        "Filtros do site (campo=opção, separados por vírgula)",
    )],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
