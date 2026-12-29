//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/bdplus (BDplus.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.bdplus";
const NAME: &str = "BDplus";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://bdplus.cc";
const ORIGINS: &[&str] = &["https://bdplus.cc"];
const MATURE: bool = true;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from BDplus.";
const MODULE: &str = "bdplus";

const CONFIG: provider::Api = provider::Api {
    routes: ["/data/search_corpus.json", "/", "/data/search_corpus.json"],
    catalog: ["/docs", "id", "title", "cover", ""],
    details: [
        "/serie_static/{work}.html",
        "",
        "h1#fhT",
        ".fh-cov img",
        "p.fh-lead",
        ".fh-au b",
        "",
        ".fh-meta a.pill.pg",
        "",
    ],
    index: [
        "/serie_static/{work}.html",
        "#tl a.tr",
        "data-k",
        ".tt",
        ".tn",
        "",
        "",
    ],
    reader: ["/_converted/{chapter}/pages.json", "/pages", "url", ""],
    filters: &[
        ("_genre", "Genre"),
        ("_sort", "Trier (popular, notes, az, year, volumes)"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
