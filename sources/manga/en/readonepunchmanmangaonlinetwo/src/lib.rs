// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readonepunchmanmangaonlinetwo and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readonepunchmanmangaonlinetwo";
const NAME: &str = "Read One-Punch Man Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww7.readopm.com";
const BASE: &str = "https://ww7.readopm.com";
const SLUG: &str = "readonepunchmanmangaonlinetwo";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read One-Punch Man Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Bug Ego", "/manga/bug-ego/"),
    ("Colored", "/manga/one-punch-man-colored/"),
    ("Eyeshield 21", "/manga/eyeshield-21/"),
    ("Mob Psycho 100", "/manga/mob-psycho-100/"),
    ("Official", "/manga/one-punch-man-official/"),
    ("One Punch Man", "/manga/one-punch-man/"),
    ("Onepunch-Man (ONE)", "/manga/onepunch-man-one/"),
    ("Reigen", "/manga/reigen/"),
    ("Versus (ONE)", "/manga/versus/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
