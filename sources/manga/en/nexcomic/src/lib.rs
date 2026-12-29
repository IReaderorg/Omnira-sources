// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/nexcomic at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.nexcomic";
const NAME: &str = "NexComic";
const LANG: &str = "en";
const SITE: &str = "https://nexcomic.com";
const BASE: &str = "https://nexcomic.com";
const SLUG: &str = "nexcomic";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NexComic · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX:&str="series";
const IDENT:&str="slug";
const COVER:&str="avatar";
const POPULAR:&str="viewed";
const RECENT:&str="newest";
const HAS_RELATED:bool=false;

#[path = "../../../../../templates/mihon_english/next.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
