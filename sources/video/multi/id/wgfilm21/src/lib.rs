// SPDX-License-Identifier: Apache-2.0
//! WGFilm21 public HTML branch. See NOTICE for CloudX attribution.
#[path = "../../../../multi/id/kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.wgfilm21";
const KEY: &str = "wgfilm21";
const NAME: &str = "WGFilm21";
const BASE: &str = "https://alternatif3.wgfilm21.net";
const DESCRIPTION: &str =
    "Telusuri film dan serial di WGFilm21. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = true;
const HOME: &str = "article.item-infinite";
const SEARCH: &str = "article.item-infinite.item";

const LISTS: &[(&str, &str)] = &[
    ("year-2026", "2026"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("anime", "Anime"),
    ("animation", "Animation"),
    ("crime", "Crime"),
    ("mystery", "Mystery"),
    ("horror", "Horror"),
    ("romance", "Romance"),
    ("thriller", "Thriller"),
    ("war", "War"),
    ("indonesia", "Indonesia"),
    ("china", "China"),
];
const PATHS: &[&str] = &[
    "year/2026/page/%d/",
    "category/action/page/%d/",
    "category/adventure/page/%d/",
    "category/anime/page/%d/",
    "category/animation/page/%d/",
    "category/crime/page/%d/",
    "category/mystery/page/%d/",
    "category/horror/page/%d/",
    "category/romance/page/%d/",
    "category/thriller/page/%d/",
    "category/war/page/%d/",
    "country/indonesia/page/%d/",
    "country/china/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 6>;
omnira_source_sdk::export_extended_source!(Guest);
