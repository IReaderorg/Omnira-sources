//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/dassouscan (DassouScan.kt).
#[path = "../../../../../templates/mihon_romance/html.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.dassouscan";
const NAME: &str = "Dassou Scan";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://dassouscan.com";
const ORIGINS: &[&str] = &["https://dassouscan.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Dassou Scan.";
const MODULE: &str = "dassouscan";

const CONFIG: provider::Layout = provider::Layout {
    routes: [
        "/catalogue?tri=popular",
        "/catalogue?tri=latest",
        "/catalogue?q={query}",
    ],
    cards: [
        "article.ap-rel",
        "a.ap-rel__title@href",
        "a.ap-rel__title",
        "img.dsc-cover-img@src",
    ],
    next: "",
    prefix: "",
    info: [
        "h1",
        ".dsc-mf__cover img@src",
        ".dsc-mf__synopsis-text",
        "",
        "",
        ".dsc-mf__tags a.dsc-mf__tag",
    ],
    chapters: [
        "div.dsc-manga-chapter-block",
        "a.dsc-manga-chapter-block__title-link@href",
        ".chapter-title",
        ".chapter-info",
    ],
    images: [
        "#dsc-chapter-reader-content .dsc-chapter-strip-img",
        "data-src|src",
    ],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
