// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/paradisescans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.paradisescans";
const NAME: &str = "Paradise Scans";
const LANG: &str = "en";
const SITE: &str = "https://paradisescans.com";
const BASE: &str = "https://paradisescans.com";
const SLUG: &str = "paradisescans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Paradise Scans · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://paradisescans.com/api";
const PREFIX:&str="series";
const IDENT:&str="slug";
const TITLE:&str="title";
const COVER:&str="cover_url";
const POPULAR:&str="sales";
const LATEST_ORDER:&str="latest_chapter";
const DEFAULT_ORDER:&str="latest_chapter";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
