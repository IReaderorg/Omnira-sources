// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/baetoon at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.baetoon";
const NAME: &str = "Baetoon";
const LANG: &str = "en";
const SITE: &str = "https://baetoon.com";
const BASE: &str = "https://baetoon.com";
const SLUG: &str = "baetoon";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Baetoon · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const PREFIX:&str="title-detail";
const IDENT:&str="id";
const COVER:&str="coverNormal";
const POPULAR:&str="most-view";
const RECENT:&str="lastest-updates";
const HAS_RELATED:bool=true;

#[path = "../../../../../templates/mihon_english/next.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
