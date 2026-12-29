// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/magusmanga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.magusmanga";
const NAME: &str = "Magus Manga";
const LANG: &str = "en";
const SITE: &str = "https://magustoon.org";
const BASE: &str = "https://magustoon.org";
const SLUG: &str = "magusmanga";
const ORIGINS: &[&str] = &[SITE, "https://api.magustoon.org"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Magus Manga · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const API:&str="https://api.magustoon.org/api";
const PREFIX:&str="series";
const IDENT:&str="slug";
const TITLE:&str="title";
const COVER:&str="cover";
const POPULAR:&str="popular";
const LATEST_ORDER:&str="latest";
const DEFAULT_ORDER:&str="popular";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
