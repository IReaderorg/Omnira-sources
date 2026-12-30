// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/yaoihub at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.yaoihub";
const NAME: &str = "Yaoihub";
const LANG: &str = "en";
const SITE: &str = "https://yaoihub.me";
const BASE: &str = "https://yaoihub.me";
const SLUG: &str = "yaoihub";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Yaoihub · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "read";
const RECOMMENDATIONS: bool = false;

#[path = "../../../../../templates/mihon_english/editions.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
