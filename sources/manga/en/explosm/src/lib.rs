// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/explosm at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.explosm";
const NAME: &str = "Cyanide & Happiness";
const LANG: &str = "en";
const SITE: &str = "https://explosm.net";
const BASE: &str = "https://explosm.net";
const SLUG: &str = "explosm";
const ORIGINS: &[&str] = &[
    SITE,
    "https://files.explosm.net",
    "https://static.explosm.net",
    "https://vhx.imgix.net",
];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Cyanide & Happiness · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_english/comics.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
