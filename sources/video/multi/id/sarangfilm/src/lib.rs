// SPDX-License-Identifier: Apache-2.0
//! Sarangfilm public HTML branch. See NOTICE for CloudX attribution.
#[path = "../../../../multi/id/kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.sarangfilm";
const KEY: &str = "sarangfilm";
const NAME: &str = "Sarangfilm";
const BASE: &str = "https://sarangfilm.diy";
const DESCRIPTION: &str =
    "Telusuri film dan serial di Sarangfilm. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = true;
const HOME: &str = "article.item-infinite";
const SEARCH: &str = "article.item-infinite";

const LISTS: &[(&str, &str)] = &[
    ("trending", "Trending"),
    ("tv", "TV Series"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("comedy", "Comedy"),
    ("drama", "Drama"),
    ("fantasy", "Fantasy"),
    ("horror", "Horror"),
    ("thriller", "Thriller"),
    ("indonesia", "Indonesia"),
    ("thailand", "Thailand"),
    ("philippines", "Philippines"),
];
const PATHS: &[&str] = &[
    "category/trending/page/%d/",
    "tv/page/%d/",
    "category/action/page/%d/",
    "category/adventure/page/%d/",
    "category/comedy/page/%d/",
    "category/drama/page/%d/",
    "category/fantasy/page/%d/",
    "category/horror/page/%d/",
    "category/thriller/page/%d/",
    "country/indonesia/page/%d/",
    "country/thailand/page/%d/",
    "country/philippines/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 6>;
omnira_source_sdk::export_extended_source!(Guest);
