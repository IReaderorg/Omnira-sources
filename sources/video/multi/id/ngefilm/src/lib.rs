// SPDX-License-Identifier: Apache-2.0
//! Ngefilm, CloudX-V2 d59a0061. Fixed public origin only, see NOTICE.
#[path = "../../kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.ngefilm";
const KEY: &str = "ngefilm";
const NAME: &str = "Ngefilm";
const BASE: &str = "https://new30.ngefilm.site";
const DESCRIPTION: &str =
    "Telusuri film dan serial di Ngefilm. Pilih pemutar publik yang didukung untuk setiap episode.";
const SERIES: bool = true;
const HOME: &str = "article.item-infinite";
const SEARCH: &str = "article.item-infinite";

const LISTS: &[(&str, &str)] = &[
    ("latest", "Terbaru"),
    ("tv", "TV Series"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("animation", "Animation"),
    ("fantasy", "Fantasy"),
    ("japan", "Japan"),
    ("indonesia", "Indonesia"),
    ("philippines", "Philippines"),
];
const PATHS: &[&str] = &[
    "year/2026/page/%d/",
    "page/%d/?s=&search=advanced&post_type=tv",
    "Genre/action/page/%d/",
    "Genre/adventure/page/%d/",
    "Genre/animation/page/%d/",
    "Genre/fantasy/page/%d/",
    "country/japan/page/%d/",
    "country/indonesia/page/%d/",
    "country/philippines/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 4>;
omnira_source_sdk::export_extended_source!(Guest);
