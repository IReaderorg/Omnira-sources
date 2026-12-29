// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/sacachispa at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.sacachispa";
const NAME: &str = "SACACHISPA";
const LANG: &str = "en";
const SITE: &str = "https://sacachispa.site";
const BASE: &str = "https://sacachispa.site";
const SLUG: &str = "sacachispa";
const ORIGINS: &[&str] = &[SITE, "https://api.sacachispa.site", "https://cdn.sacachispa.site"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "SACACHISPA · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://api.sacachispa.site/api";

#[path = "../../../../../templates/mihon_english/catalog.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
