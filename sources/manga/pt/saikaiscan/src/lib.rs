//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/pt/saikaiscan (Dto.kt, Filters.kt, SaikaiScan.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.pt.saikaiscan";
const NAME: &str = "Saikai Scan";
const LANGUAGE: &str = "pt-BR";
const SITE: &str = "https://housesaikai.net";
const ORIGINS: &[&str] = &[
    "https://housesaikai.net",
    "https://api.housesaikai.net",
    "https://s3-beta.housesaikai.net",
];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Saikai Scan.";
const MODULE: &str = "saikaiscan";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "https://api.housesaikai.net/api/stories?format=2&q={query}&sortProperty=pageViews&sortDirection=desc&page={page}&per_page=12&relationships=language,type,format",
        "https://api.housesaikai.net/api/lancamentos?format=2&page={page}&per_page=12&relationships=language,type,format,latestReleases.separator",
        "https://api.housesaikai.net/api/stories?format=2&q={query}&sortProperty=pageViews&sortDirection=desc&page={page}&per_page=12&relationships=language,type,format",
    ],
    catalog: ["/data", "slug", "title", "image", "/meta/last_page"],
    details: [
        "https://api.housesaikai.net/api/stories?format=2&slug={work}&per_page=1&relationships=releases,language,type,format,artists,status",
        "/data/0",
        "title",
        "image",
        "synopsis",
        "authors|artists",
        "status/name",
        "genres",
        "name",
    ],
    index: [
        "https://api.housesaikai.net/api/stories?format=2&slug={work}&per_page=1&relationships=releases,language,type,format,artists,status",
        "/data/0/releases",
        "id",
        "title",
        "chapter",
        "published_at",
        "",
    ],
    reader: [
        "https://api.housesaikai.net/api/releases/{chapter}?relationships=releaseImages",
        "/data/release_images",
        "image",
        "",
    ],
    filters: &[
        ("genres", "Gêneros"),
        ("country", "País"),
        ("status", "Status"),
    ],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
