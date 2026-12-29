//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/mangasoriginesfr (Dto.kt, Filters.kt, MangasOriginesFr.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.mangasoriginesfr";
const NAME: &str = "Mangas Kaï";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://mangaskai.com";
const ORIGINS: &[&str] = &["https://mangaskai.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Mangas Kaï.";
const MODULE: &str = "mangasoriginesfr";

const CONFIG: provider::Api = provider::Api {
    routes: ["/wp/oeuvres", "/wp/oeuvres", "/wp/oeuvres"],
    catalog: ["/s", "2", "1", "3", ""],
    details: [
        "/wp/fiche/{work}",
        "/s",
        "t",
        "couv",
        "synopsis",
        "auteurs|artistes",
        "statut",
        "genres",
        "nom",
    ],
    index: [
        "/wp/fiche/{work}",
        "/s/chapitres",
        "slug",
        "nom",
        "",
        "date",
        "",
    ],
    reader: ["/wp/chapitre/{work}/{chapter}", "/pages", "u", ""],
    filters: &[
        ("_genre", "Genre"),
        ("_sort", "Trier (populaire, recents, notes, az)"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
