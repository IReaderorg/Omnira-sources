// SPDX-License-Identifier: Apache-2.0
//! Filmlokal public HTML branch. See NOTICE for CloudX attribution.
#[path = "../../../../multi/id/kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.filmlokal";
const KEY: &str = "filmlokal";
const NAME: &str = "Filmlokal";
const BASE: &str = "https://jorivet.com";
const DESCRIPTION: &str =
    "Telusuri film di Filmlokal. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = false;
const HOME: &str = "article.item";
const SEARCH: &str = "article.item";

const LISTS: &[(&str, &str)] = &[
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("animation", "Animation"),
    ("comedy", "Comedy"),
    ("crime", "Crime"),
    ("horror", "Horror"),
    ("mystery", "Mystery"),
    ("sci-fi", "Sci Fi"),
    ("thriller", "Thriller"),
    ("philippines", "Philippines"),
    ("korea", "Korea"),
];
const PATHS: &[&str] = &[
    "action/page/%d/",
    "adventure/page/%d/",
    "animation/page/%d/",
    "comedy/page/%d/",
    "crime/page/%d/",
    "horror/page/%d/",
    "mystery/page/%d/",
    "sci-fi/page/%d/",
    "thriller/page/%d/",
    "country/philippines/page/%d/",
    "country/korea/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 5>;
omnira_source_sdk::export_extended_source!(Guest);
