//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/aralosbd (AralosBD.kt, Dto.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.aralosbd";
const NAME: &str = "AralosBD";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://aralosbd.fr";
const ORIGINS: &[&str] = &["https://aralosbd.fr"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from AralosBD.";
const MODULE: &str = "aralosbd";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/manga/search?s=sort:allviews;limit:24;-id:3;page:{zero};order:desc",
        "/manga/search?s=sort:id;limit:24;-id:3;page:{zero};order:desc",
        "/manga/search?s=page:{zero};sort:id;order:desc;text:{query}",
    ],
    catalog: ["/mangas", "id", "title", "icon", "/page_count"],
    details: [
        "/manga/api?get=manga&id={work}",
        "",
        "main_title",
        "icon",
        "fulldescription|description",
        "authors",
        "",
        "tags",
        "tag",
    ],
    index: [
        "/manga/api?get=chapters&manga={work}",
        "",
        "chapter_id",
        "chapter_title",
        "chapter_number",
        "chapter_release_time",
        "",
    ],
    reader: ["/manga/api?get=pages&chapter={chapter}", "/links", ".", ""],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
