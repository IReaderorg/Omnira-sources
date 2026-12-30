// SPDX-License-Identifier: Apache-2.0
//! Pusatfilm, CloudX-V2 d59a0061. Fixed public origin only, see NOTICE.
#[path = "../../kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.pusatfilm";
const KEY: &str = "pusatfilm";
const NAME: &str = "Pusatfilm";
const BASE: &str = "https://pf21.net";
const DESCRIPTION: &str = "Telusuri film dan serial di Pusatfilm. Pilih pemutar publik yang didukung untuk setiap episode.";
const SERIES: bool = true;
const HOME: &str = "article.item";
const SEARCH: &str = "article.item";

const LISTS: &[(&str, &str)] = &[
    ("latest", "Terbaru"),
    ("trending", "Trending"),
    ("tv", "TV Series"),
    ("action", "Action"),
    ("animation", "Animation"),
    ("comedy", "Comedy"),
    ("drama", "Drama"),
    ("fantasy", "Fantasy"),
    ("horror", "Horror"),
    ("romance", "Romance"),
    ("war", "War"),
    ("china", "China"),
    ("japan", "Japan"),
    ("philippines", "Philippines"),
    ("thailand", "Thailand"),
];
const PATHS: &[&str] = &[
    "film-terbaru/page/%d/",
    "trending/page/%d/",
    "series-terbaru/page/%d/",
    "genre/action/page/%d/",
    "genre/animation/page/%d/",
    "genre/comedy/page/%d/",
    "genre/drama/page/%d/",
    "genre/fantasy/page/%d/",
    "genre/horror/page/%d/",
    "genre/romance/page/%d/",
    "genre/war/page/%d/",
    "country/china/page/%d/",
    "country/japan/page/%d/",
    "country/philippines/page/%d/",
    "country/thailand/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 5>;
omnira_source_sdk::export_extended_source!(Guest);
