// SPDX-License-Identifier: Apache-2.0
//! Kawanfilm public HTML branch. See NOTICE for CloudX attribution.
pub mod gmr;

const ID: &str = "org.omnira.id.kawanfilm";
const KEY: &str = "kawanfilm";
const NAME: &str = "Kawanfilm";
const BASE: &str = "https://tv2.kawanfilm21.co";
const DESCRIPTION: &str =
    "Telusuri film dan serial di Kawanfilm. Hanya tautan video langsung yang dapat dipilih.";
const SERIES: bool = true;
const HOME: &str = "article.item";
const SEARCH: &str = "article.item";

const LISTS: &[(&str, &str)] = &[
    ("latest", "Update Terbaru"),
    ("box-office", "Box Office"),
    ("action", "Action"),
    ("animation", "Animation"),
    ("comedy", "Comedy"),
    ("drama", "Drama"),
    ("horror", "Horror"),
    ("war", "War"),
    ("china", "China"),
    ("japan", "Japan"),
    ("philippines", "Philippines"),
    ("thailand", "Thailand"),
];
const PATHS: &[&str] = &[
    "page/%d/?s&search=advanced&post_type=movie&index&orderby&genre&movieyear&country&quality=",
    "category/box-office/page/%d/",
    "category/action/page/%d/",
    "category/animation/page/%d/",
    "category/comedy/page/%d/",
    "category/drama/page/%d/",
    "category/horror/page/%d/",
    "category/war/page/%d/",
    "country/china/page/%d/",
    "country/japan/page/%d/",
    "country/philippines/page/%d/",
    "country/thailand/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 6>;
omnira_source_sdk::export_extended_source!(Guest);
