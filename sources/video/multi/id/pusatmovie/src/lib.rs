// SPDX-License-Identifier: Apache-2.0
//! Pusatmovie public HTML branch. See NOTICE for CloudX attribution.
#[path = "../../../../multi/id/kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.pusatmovie";
const KEY: &str = "pusatmovie";
const NAME: &str = "Pusatmovie";
const BASE: &str = "https://refugepdx.com";
const DESCRIPTION: &str =
    "Telusuri film dan serial di Pusatmovie. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = true;
const HOME: &str = "article.item-infinite";
const SEARCH: &str = "article.item-infinite";

const LISTS: &[(&str, &str)] = &[
    ("year-2026", "2026"),
    ("serial-tv", "TV Series"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("comedy", "Comedy"),
    ("crime", "Crime"),
    ("drama", "Drama"),
    ("fantasy", "Fantasy"),
    ("horror", "Horror"),
    ("mystery", "Mystery"),
    ("romance", "Romance"),
    ("china", "China"),
    ("indonesia", "Indonesia"),
    ("korea", "Korea"),
    ("philippines", "Philippines"),
    ("thailand", "Thailand"),
];
const PATHS: &[&str] = &[
    "year/2026/page/%d/",
    "category/serial-tv/page/%d/",
    "category/action/page/%d/",
    "category/adventure/page/%d/",
    "category/comedy/page/%d/",
    "category/crime/page/%d/",
    "category/drama/page/%d/",
    "category/fantasy/page/%d/",
    "category/horror/page/%d/",
    "category/mystery/page/%d/",
    "category/romance/page/%d/",
    "country/china/page/%d/",
    "country/indonesia/page/%d/",
    "country/korea/page/%d/",
    "country/philippines/page/%d/",
    "country/thailand/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 6>;
omnira_source_sdk::export_extended_source!(Guest);
