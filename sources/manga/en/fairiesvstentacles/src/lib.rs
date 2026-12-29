// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/fairiesvstentacles at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.fairiesvstentacles";
const NAME: &str = "Fairies vs Tentacles";
const LANG: &str = "en";
const SITE: &str = "https://eldrikdgt.com";
const BASE: &str = "https://eldrikdgt.com";
const SLUG: &str = "fairiesvstentacles";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Fairies vs Tentacles · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const ARCHIVES: &[(&str, &str, &str)] = &[
    ("/fvt/main/", "Fairies vs Tentacles", "Eldrik"),
    (
        "/fvt/qna/",
        "Fairies vs Tentacles: Character Questions",
        "Eldrik",
    ),
];

#[path = "../../../../../templates/mihon_english/comic.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
