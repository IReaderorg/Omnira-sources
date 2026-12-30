// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/readcomicsonlinelol at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.readcomicsonlinelol";
const NAME: &str = "ReadComicsOnline.lol";
const LANG: &str = "en";
const SITE: &str = "https://readcomicsonline.lol";
const BASE: &str = "https://readcomicsonline.lol";
const SLUG: &str = "readcomicsonlinelol";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ReadComicsOnline.lol · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PREFIX: &str = "comic";
const RECOMMENDATIONS: bool = false;

#[path = "../../../../../templates/mihon_english/editions.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
