// SPDX-License-Identifier: Apache-2.0
//! KlikXXi, CloudX-V2 d59a0061. Fixed public origin only, see NOTICE.
#[path = "../../kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.klikxxi";
const KEY: &str = "klikxxi";
const NAME: &str = "KlikXXi";
const BASE: &str = "https://klikxxi.shop";
const DESCRIPTION: &str =
    "Telusuri film dan serial di KlikXXi. Pilih pemutar publik yang didukung untuk setiap episode.";
const SERIES: bool = true;
const HOME: &str = "article.item-infinite";
const SEARCH: &str = "article.item-infinite";

const LISTS: &[(&str, &str)] = &[
    ("latest", "Terbaru"),
    ("tv", "TV Series"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("comedy", "Comedy"),
    ("cartoon", "Cartoon"),
    ("crime", "Crime"),
    ("drama", "Drama"),
    ("fantasy", "Fantasy"),
    ("family", "Family"),
    ("horror", "Horror"),
    ("mystery", "Mystery"),
    ("romance", "Romance"),
    ("scifi", "Science Fiction"),
    ("thriller", "Thriller"),
    ("war", "War"),
];
const PATHS: &[&str] = &[
    "year/2026/page/%d/",
    "tv/page/%d/",
    "category/action/page/%d/",
    "category/adventure/page/%d/",
    "category/comedy/page/%d/",
    "category/cartoon/page/%d/",
    "category/crime/page/%d/",
    "category/drama/page/%d/",
    "category/fantasy/page/%d/",
    "category/family/page/%d/",
    "category/horror/page/%d/",
    "category/mystery/page/%d/",
    "category/roman/page/%d/",
    "category/science-fiction/page/%d/",
    "category/thriller/page/%d/",
    "category/war/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 4>;
omnira_source_sdk::export_extended_source!(Guest);
