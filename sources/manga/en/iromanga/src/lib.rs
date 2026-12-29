// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/iromanga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.iromanga";
const NAME: &str = "Iro Manga";
const LANG: &str = "en";
const SITE: &str = "https://iromanga.com";
const BASE: &str = "https://iromanga.com";
const SLUG: &str = "iromanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Iro Manga · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PREFIX:&str="series";
const IDENT:&str="slug";
const COVER:&str="cover";
const POPULAR:&str="";
const RECENT:&str="";
const HAS_RELATED:bool=true;

#[path = "../../../../../templates/mihon_english/next.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
