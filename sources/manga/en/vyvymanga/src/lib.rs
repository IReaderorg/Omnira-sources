// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/vyvymanga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.vyvymanga";
const NAME: &str = "VyvyManga";
const LANG: &str = "en";
const SITE: &str = "https://mangavyvy.net";
const SLUG: &str = "vyvymanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "Public English comics on VyvyManga. Only currently listed chapters are available.";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_english/vyvymanga.rs"]
mod family;
include!("../../../../../templates/mihon_mangathemesia/reader.rs");
