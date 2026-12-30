// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/pornhwadbreader at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.pornhwadbreader";
const NAME: &str = "PornhwaDB Reader";
const LANG: &str = "en";
const SITE: &str = "https://pornhwareader.com";
const BASE: &str = "https://pornhwareader.com";
const SLUG: &str = "pornhwadbreader";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "PornhwaDB Reader · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "series";
const RECOMMENDATIONS: bool = true;

#[path = "../../../../../templates/mihon_english/editions.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
