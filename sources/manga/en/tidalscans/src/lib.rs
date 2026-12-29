// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/tidalscans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.tidalscans";
const NAME: &str = "Tidal Scans";
const LANG: &str = "en";
const SITE: &str = "https://tidalscans.com";
const BASE: &str = "https://tidalscans.com";
const SLUG: &str = "tidalscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Tidal Scans · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://tidalscans.com/api/v1";
const PREFIX:&str="series";
const IDENT:&str="slug";
const TITLE:&str="title";
const COVER:&str="cover";
const POPULAR:&str="";
const LATEST_ORDER:&str="";
const DEFAULT_ORDER:&str="";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
