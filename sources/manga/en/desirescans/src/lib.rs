// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/desirescans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.desirescans";
const NAME: &str = "DesireScans";
const LANG: &str = "en";
const SITE: &str = "https://desirescans.com";
const BASE: &str = "https://desirescans.com";
const SLUG: &str = "desirescans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "DesireScans · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX:&str="series/comic";
const IDENT:&str="urlSlug";
const COVER:&str="coverImage";
const POPULAR:&str="popular";
const RECENT:&str="updated";
const HAS_RELATED:bool=false;

#[path = "../../../../../templates/mihon_english/next.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
