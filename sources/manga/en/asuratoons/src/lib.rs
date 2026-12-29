// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/asuratoons at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.asuratoons";
const NAME: &str = "Asuratoons (unoriginal)";
const LANG: &str = "en";
const SITE: &str = "https://www.asuratoons.info";
const BASE: &str = "https://www.asuratoons.info";
const SLUG: &str = "asuratoons";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Asuratoons (unoriginal) · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX:&str="manga";
const IDENT:&str="slug";
const COVER:&str="coverImage";
const POPULAR:&str="popular";
const RECENT:&str="latest";
const HAS_RELATED:bool=false;

#[path = "../../../../../templates/mihon_english/next.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
