// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/lgbtoon at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.lgbtoon";
const NAME: &str = "LGBToon";
const LANG: &str = "en";
const SITE: &str = "https://lgbtoon.com";
const BASE: &str = "https://lgbtoon.com";
const SLUG: &str = "lgbtoon";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "LGBToon · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "title";
const RECOMMENDATIONS: bool = false;

#[path = "../../../../../templates/mihon_english/editions.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
