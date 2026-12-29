// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangade at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangade";
const NAME: &str = "MangaDE";
const LANG: &str = "en";
const SITE: &str = "https://mangade.io";
const BASE: &str = "https://mangade.io";
const SLUG: &str = "mangade";
const ORIGINS: &[&str] = &[SITE, "https://api.mangade.io"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaDE · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://api.mangade.io/api";
const PREFIX:&str="comic";
const IDENT:&str="id";
const TITLE:&str="name";
const COVER:&str="image";
const POPULAR:&str="most-viewed";
const LATEST_ORDER:&str="newest";
const DEFAULT_ORDER:&str="newest";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
