// SPDX-License-Identifier: Apache-2.0
//! Dutamovie public HTML branch. See NOTICE for CloudX attribution.
#[path = "../../../../multi/id/kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.dutamovie";
const KEY: &str = "dutamovie";
const NAME: &str = "Dutamovie";
const BASE: &str = "https://offshorebankservices.com";
const DESCRIPTION: &str =
    "Telusuri film dan serial di Dutamovie. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = true;
const HOME: &str = "article.item";
const SEARCH: &str = "article.item-infinite";

const LISTS: &[(&str, &str)] = &[
    ("box-office", "Box Office"),
    ("serial-tv", "TV Series"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("animation", "Animation"),
    ("comedy", "Comedy"),
    ("crime", "Crime"),
    ("drama", "Drama"),
    ("fantasy", "Fantasy"),
    ("horror", "Horror"),
    ("mystery", "Mystery"),
    ("romance", "Romance"),
    ("science-fiction", "Science Fiction"),
    ("thriller", "Thriller"),
    ("china", "China"),
    ("indonesia", "Indonesia"),
    ("korea", "Korea"),
    ("philippines", "Philippines"),
    ("thailand", "Thailand"),
];
const PATHS: &[&str] = &[
    "category/box-office/page/%d/",
    "category/serial-tv/page/%d/",
    "action/page/%d/",
    "adventure/page/%d/",
    "animation/page/%d/",
    "comedy/page/%d/",
    "crime/page/%d/",
    "drama/page/%d/",
    "fantasy/page/%d/",
    "horror/page/%d/",
    "mystery/page/%d/",
    "romance/page/%d/",
    "science-fiction/page/%d/",
    "thriller/page/%d/",
    "country/china/page/%d/",
    "country/indonesia/page/%d/",
    "country/korea/page/%d/",
    "country/philippines/page/%d/",
    "country/thailand/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 6>;
omnira_source_sdk::export_extended_source!(Guest);
