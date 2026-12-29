// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/xomanga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.xomanga";
const NAME: &str = "XoManga";
const LANG: &str = "en";
const SITE: &str = "https://www.xomanga.site";
const BASE: &str = "https://www.xomanga.site";
const SLUG: &str = "xomanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "XoManga · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://www.xomanga.site";

#[path = "../../../../../templates/mihon_english/catalog.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
