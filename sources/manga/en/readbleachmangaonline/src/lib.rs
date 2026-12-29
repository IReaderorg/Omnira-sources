// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readbleachmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readbleachmangaonline";
const NAME: &str = "Read Bleach Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww8.readbleachmanga.com";
const BASE: &str = "https://ww8.readbleachmanga.com";
const SLUG: &str = "readbleachmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Bleach Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Bleach", "/manga/bleach/"),
    (
        "Bleach Digital Colored Comics",
        "/manga/bleach-digital-colored-comics/",
    ),
    ("Bleach: The Unforgivens", "/manga/bleach-the-unforgivens/"),
    (
        "Bleach: Can't Fear Your Own World",
        "/manga/bleach-cant-fear-your-own-world/",
    ),
    (
        "Bleach Unmasked Short Stories",
        "/manga/bleach-unmasked-short-stories/",
    ),
    (
        "Bleach One Shot: Burn the Witch",
        "/manga/bleach-one-shot-burn-the-witch/",
    ),
    ("Zombie Powder", "/manga/zombie-powder/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
