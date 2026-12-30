// SPDX-License-Identifier: Apache-2.0
//! Savefilm public HTML branch. See NOTICE for CloudX attribution.
#[path = "../../../../multi/id/kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.savefilm";
const KEY: &str = "savefilm";
const NAME: &str = "Savefilm";
const BASE: &str = "https://new13.savefilm21info.com";
const DESCRIPTION: &str =
    "Telusuri film dan serial di Savefilm. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = true;
const HOME: &str = "article.item-infinite";
const SEARCH: &str = "article.item-infinite";

const LISTS: &[(&str, &str)] = &[
    ("year-2025", "2025"),
    ("tv", "TV Series"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("animation", "Animation"),
    ("comedy", "Comedy"),
    ("crime", "Crime"),
    ("drama", "Drama"),
    ("horror", "Horror"),
    ("mystery", "Mystery"),
    ("korea", "Korea"),
    ("japan", "Japan"),
];
const PATHS: &[&str] = &[
    "year/2025/page/%d/",
    "tv/page/%d/",
    "genre/action/page/%d/",
    "genre/adventure/page/%d/",
    "genre/animation/page/%d/",
    "genre/comedy/page/%d/",
    "genre/crime/page/%d/",
    "genre/drama/page/%d/",
    "genre/horror/page/%d/",
    "genre/mystery/page/%d/",
    "country/korea/page/%d/",
    "country/japan/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 6>;
omnira_source_sdk::export_extended_source!(Guest);
