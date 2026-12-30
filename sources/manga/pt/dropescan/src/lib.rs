//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/dropescan (DropeScan.kt, Dto.kt, Filters.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.dropescan";
const NAME: &str = "Drope Scan";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://beta.dropescan.com";
const ORIGINS: &[&str] = &[
    "https://beta.dropescan.com",
    "https://api.dropescan.com",
    "https://bucket-1.dropescan.com",
];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Drope Scan.";
const MODULE: &str = "dropescan";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.dropescan.com/v1/obras?limit=20&offset={offset20}",
        "https://api.dropescan.com/v1/chapters/recent?page={page}",
        "https://api.dropescan.com/v1/obras?limit=20&offset={offset20}&query={query}",
    ],
    catalog: ["/data", "ObraId", "Title", "Banners", "drope"],
    details: [
        "/obras/{work}",
        "",
        "Title",
        "Banners",
        "Synopsis",
        "Authors|Artists",
        "Status",
        "Genres",
        "GenreName",
    ],
    index: [
        "https://api.dropescan.com/v1/obras/{work}/chapters",
        "/data/chapters",
        "ChapterId",
        "ChapterName",
        "ChapterNumber",
        "CreatedAt",
        "",
    ],
    reader: [
        "https://api.dropescan.com/v1/chapter/{chapter}",
        "/data/chapter/ChapterContent",
        "variants/high/source|Variants/high/source|sourceHigh|SourceHigh|source|Source",
        "",
    ],
    filters: &[
        ("sortBy", "Ordem"),
        ("year", "Ano"),
        ("includedTags[]", "Incluir"),
        ("excludedTags[]", "Excluir"),
        ("includedTagsMode", "Modo de inclusão"),
        ("excludedTagsMode", "Modo de exclusão"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
