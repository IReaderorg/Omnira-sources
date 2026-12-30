// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/neonichiban at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.neonichiban";
const NAME: &str = "Neon Ichiban Previews";
const LANG: &str = "en";
const SITE: &str = "https://neonichiban.com";
const SLUG: &str = "neonichiban";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "Public issue previews on Neon Ichiban. Full issues and collections are unavailable.";
const MATURE: bool = true;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_english/neonichiban.rs"]
mod family;
include!("../../../../../templates/mihon_mangathemesia/reader.rs");
