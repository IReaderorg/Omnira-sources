// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/luxmanga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.luxmanga";
const NAME: &str = "LuxManga";
const LANG: &str = "en";
const SITE: &str = "https://luxmanhwa.com";
const BASE: &str = "https://luxmanhwa.com";
const SLUG: &str = "luxmanga";
const ORIGINS: &[&str] = &[SITE, "https://api.luxmanhwa.com"];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "LuxManga · en · manhwa";
const MATURE: bool = false;
const LATEST: bool = true;
const API:&str="https://api.luxmanhwa.com";
const PREFIX:&str="series";
const IDENT:&str="id";
const TITLE:&str="title";
const COVER:&str="cover_url";
const POPULAR:&str="";
const LATEST_ORDER:&str="";
const DEFAULT_ORDER:&str="";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
