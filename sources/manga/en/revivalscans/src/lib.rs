// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/revivalscans at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.revivalscans";
const NAME: &str = "Revival Scans";
const LANG: &str = "en";
const SITE: &str = "https://www.revivalscans.com";
const BASE: &str = "https://www.revivalscans.com";
const SLUG: &str = "revivalscans";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Revival Scans · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;
const PREFIX:&str="series";
const IDENT:&str="id";
const COVER:&str="coverImage";
const POPULAR:&str="";
const RECENT:&str="";
const HAS_RELATED:bool=false;

#[path = "../../../../../templates/mihon_english/next.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
