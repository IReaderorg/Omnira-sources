// SPDX-License-Identifier: Apache-2.0
//! LayarWarna public HTML branch. See NOTICE for CloudX attribution.
#[path = "../../../../multi/id/kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.layarwarna";
const KEY: &str = "layarwarna";
const NAME: &str = "LayarWarna";
const BASE: &str = "https://free.layarwarna21.tv";
const DESCRIPTION: &str =
    "Telusuri film di LayarWarna. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = false;
const HOME: &str = "article.item";
const SEARCH: &str = "article.item";

const LISTS: &[(&str, &str)] = &[
    ("bioskopkeren", "Box Office"),
    ("action", "Action"),
    ("animation", "Animation"),
    ("comedy", "Comedy"),
    ("drama", "Drama"),
    ("romance", "Romance"),
    ("thriller", "Thriller"),
    ("war", "War"),
    ("china", "China"),
    ("indonesia", "Indonesia"),
    ("philippines", "Philippines"),
];
const PATHS: &[&str] = &[
    "genre/bioskopkeren/page/%d/",
    "action/page/%d/",
    "animation/page/%d/",
    "comedy/page/%d/",
    "drama/page/%d/",
    "romance/page/%d/",
    "thriller/page/%d/",
    "war/page/%d/",
    "country/china/page/%d/",
    "country/indonesia/page/%d/",
    "country/philippines/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 6>;
omnira_source_sdk::export_extended_source!(Guest);
