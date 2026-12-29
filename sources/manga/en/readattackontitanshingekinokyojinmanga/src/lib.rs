// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readattackontitanshingekinokyojinmanga and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readattackontitanshingekinokyojinmanga";
const NAME: &str = "Read Attack on Titan Shingeki no Kyojin Manga";
const LANG: &str = "en";
const SITE: &str = "https://ww13.readsnk.com";
const BASE: &str = "https://ww13.readsnk.com";
const SLUG: &str = "readattackontitanshingekinokyojinmanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Attack on Titan Shingeki no Kyojin Manga · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Shingeki No Kyojin", "/manga/shingeki-no-kyojin/"),
    ("Colored", "/manga/shingeki-no-kyojin-colored/"),
    (
        "Before the Fall",
        "/manga/shingeki-no-kyojin-before-the-fall/",
    ),
    ("Lost Girls", "/manga/shingeki-no-kyojin-lost-girls/"),
    ("No Regrets", "/manga/attack-on-titan-no-regrets/"),
    ("Junior High", "/manga/attack-on-titan-junior-high/"),
    (
        "Guidebook",
        "/manga/attack-on-titan-guidebook-inside-outside/",
    ),
    (
        "Harsh Mistress",
        "/manga/attack-on-titan-harsh-mistress-of-the-city/",
    ),
    ("Anthology", "/manga/attack-on-titan-anthology/"),
    ("Art Book", "/manga/attack-on-titan-exclusive-art-book/"),
    ("Spoof", "/manga/spoof-on-titan/"),
    (
        "No Regrets Colored",
        "/manga/attack-on-titan-no-regrets-colored/",
    ),
    (
        "BTF Light Novel",
        "/manga/attack-on-titan-before-the-fall-light-novel/",
    ),
    (
        "Best of SNK",
        "/manga/the-best-of-attack-on-titan-in-color/",
    ),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
