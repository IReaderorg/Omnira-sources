//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/punkrecords (Dto.kt, PunkRecords.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.punkrecords";
const NAME: &str = "Punk Records";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://punkrecordz.com";
const ORIGINS: &[&str] = &["https://punkrecordz.com"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Punk Records.";
const MODULE: &str = "punkrecords";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/api/mangas?sort=popular&page={page}&perPage=24",
        "/api/mangas?sort=updated&page={page}&perPage=24",
        "/api/search?q={query}&page={page}&perPage=24",
    ],
    catalog: ["/items", "slug", "title", "coverUrl", "/totalPages"],
    details: [
        "/api/mangas/{work}",
        "/manga",
        "title",
        "coverFullUrl|coverUrl",
        "description",
        "author|artist",
        "",
        "genres",
        "",
    ],
    index: [
        "/api/mangas/{work}",
        "/chapters",
        "slug",
        "title",
        "number",
        "publishedAt",
        "",
    ],
    reader: [
        "/api/mangas/{work}/chapters/{chapter}/reader",
        "/pages",
        "coloredUrl|url",
        "",
    ],
    filters: &[],
    ascending: true,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
