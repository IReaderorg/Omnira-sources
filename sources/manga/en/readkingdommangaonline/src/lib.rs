// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readkingdommangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readkingdommangaonline";
const NAME: &str = "Read Kingdom Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww6.readkingdom.com";
const BASE: &str = "https://ww6.readkingdom.com";
const SLUG: &str = "readkingdommangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Kingdom Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Kingdom", "/manga/kingdom/"),
    ("Li Mu", "/manga/li-mu/"),
    ("Meng Wu & Chu Zi", "/manga/meng-wu-and-chu-zi-one-shot/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
