// SPDX-License-Identifier: Apache-2.0
//! Indomax, CloudX-V2 d59a0061. Fixed public origin only, see NOTICE.
#[path = "../../kawanfilm/src/gmr.rs"]
pub mod gmr;

const ID: &str = "org.omnira.id.indomax";
const KEY: &str = "indomax";
const NAME: &str = "Indomax";
const BASE: &str = "https://idmxl.ink";
const DESCRIPTION: &str =
    "Telusuri film dan serial di Indomax. Pilih pemutar publik yang didukung untuk setiap episode.";
const SERIES: bool = true;
const HOME: &str = "article.item-infinite";
const SEARCH: &str = "article.item-infinite";

const LISTS: &[(&str, &str)] = &[
    ("box-office", "Box Office"),
    ("tv", "TV Series"),
    ("action", "Action"),
    ("adventure", "Adventure"),
    ("animation", "Animation"),
    ("anime", "Anime"),
    ("comedy", "Comedy"),
    ("donghua", "Donghua"),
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
    "category/action/page/%d/",
    "category/adventure/page/%d/",
    "category/animation/page/%d/",
    "category/anime/page/%d/",
    "category/comedy/page/%d/",
    "category/donghua/page/%d/",
    "category/thriller/page/%d/",
    "country/china/page/%d/",
    "country/indonesia/page/%d/",
    "country/korea/page/%d/",
    "country/philippines/page/%d/",
    "country/thailand/page/%d/",
];

type Guest = omnira_regional_video::Guest<omnira_regional_video::web::Hosted<gmr::Registration>, 4>;
omnira_source_sdk::export_extended_source!(Guest);
