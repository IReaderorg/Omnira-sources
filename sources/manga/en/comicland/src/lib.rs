// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/comicland at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.comicland";
const NAME: &str = "ComicLand";
const LANG: &str = "en";
const SITE: &str = "https://comicland.org";
const BASE: &str = "https://comicland.org";
const SLUG: &str = "comicland";
const ORIGINS: &[&str] = &[SITE, "https://api.comicland.org"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ComicLand · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const PREFIX: &str = "comic";
const API: &str = "https://api.comicland.org/api";

#[path = "../../../../../templates/mihon_english/json.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
