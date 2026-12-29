//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/fr/poseidonscans (Dto.kt, PoseidonScans.kt).
#[path = "../../../../../templates/mihon_romance/api.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_romance/shared.rs"]
mod shared;

const ID: &str = "org.omnira.fr.poseidonscans";
const NAME: &str = "Poseidon Scans";
const LANGUAGE: &str = "fr";
const SITE: &str = "https://poseidon-scans.net";
const ORIGINS: &[&str] = &["https://poseidon-scans.net"];
const MATURE: bool = false;
const LATEST: bool = true;
const KIND: &str = "manga";
const DESCRIPTION: &str = "Illustrated series from Poseidon Scans.";
const MODULE: &str = "poseidonscans";

const CONFIG: provider::Api = provider::Api {
    routes: [
        "/",
        "/api/manga/lastchapters?limit=16&page={page}",
        "/series?search={query}&page={page}",
    ],
    catalog: ["/data", "slug", "title", "slug", "poseidon"],
    details: [
        "/serie/{work}",
        "",
        "title",
        "slug",
        "description",
        "author|artist",
        "status",
        "categories",
        "name",
    ],
    index: [
        "/serie/{work}",
        "/chapters",
        "number",
        "title",
        "number",
        "createdAt",
        "",
    ],
    reader: [
        "/serie/{work}/chapter/{chapter}",
        "/initialData/images",
        "originalUrl",
        "order",
    ],
    filters: &[],
    ascending: false,
};

omnira_source_sdk::export_extended_source!(reader::Reader);
