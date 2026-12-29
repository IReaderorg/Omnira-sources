// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/stonescape at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.stonescape";
const NAME: &str = "StoneScape";
const LANG: &str = "en";
const SITE: &str = "https://stonescape.xyz";
const BASE: &str = "https://stonescape.xyz";
const SLUG: &str = "stonescape";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "StoneScape · en · manhwa";
const MATURE: bool = false;
const LATEST: bool = true;
const API:&str="https://stonescape.xyz/api";
const PREFIX:&str="series";
const IDENT:&str="slug";
const TITLE:&str="title";
const COVER:&str="coverUrl";
const POPULAR:&str="";
const LATEST_ORDER:&str="";
const DEFAULT_ORDER:&str="";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
