// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/clonemanga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.clonemanga";
const NAME: &str = "Clone Manga";
const LANG: &str = "en";
const SITE: &str = "https://manga.clone-army.org";
const BASE: &str = "https://manga.clone-army.org";
const SLUG: &str = "clonemanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Clone Manga · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_english/comics.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
