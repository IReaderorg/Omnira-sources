// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readkagurabachimangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readkagurabachimangaonline";
const NAME: &str = "Read Kagurabachi Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww2.readkagurabachimanga.com";
const BASE: &str = "https://ww2.readkagurabachimanga.com";
const SLUG: &str = "readkagurabachimangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Kagurabachi Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Kagurabachi", "/manga/kagurabachi/"),
    ("Enten", "/manga/enten/"),
    ("Chain", "/manga/chain/"),
    ("Roku no Meiyaku", "/manga/roks-death-testament/"),
    ("Madogiwa de Amu", "/manga/knitting-by-the-window/"),
    ("Farewell! Cherry Boy!", "/manga/farewell-cherry-boy/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
