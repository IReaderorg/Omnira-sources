// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/snafucomic at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.snafucomic";
const NAME: &str = "Snafu Comics";
const LANG: &str = "en";
const SITE: &str = "https://www.snafu-comics.com";
const BASE: &str = "https://www.snafu-comics.com";
const SLUG: &str = "snafucomic";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Snafu Comics · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_english/comics.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
