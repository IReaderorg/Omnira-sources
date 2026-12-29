// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readonepiecemangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readonepiecemangaonline";
const NAME: &str = "Read One Piece Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww13.readonepiece.com";
const BASE: &str = "https://ww13.readonepiece.com";
const SLUG: &str = "readonepiecemangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read One Piece Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("One Piece", "/manga/one-piece/"),
    ("Colored", "/manga/one-piece-digital-colored-comics/"),
    ("Soma x Sanji", "/manga/shokugeki-no-sanji-one-shot/"),
    ("OP x Toriko", "/manga/one-piece-x-toriko/"),
    ("Party", "/manga/one-piece-party/"),
    ("DB x OP", "/manga/dragon-ball-x-one-piece/"),
    ("Wanted!", "/manga/wanted-one-piece/"),
    ("Ace's Story", "/manga/one-piece-ace-s-story/"),
    ("Omake", "/manga/one-piece-omake/"),
    ("Vivre Card", "/manga/vivre-card-databook/"),
    ("Pirate Recipes", "/manga/one-piece-pirate-recipes/"),
    ("Databook", "/manga/one-piece-databook/"),
    ("Ace's Story Manga", "/manga/one-piece-ace-story-manga/"),
    ("OP Academy", "/manga/one-piece-academy/"),
    ("MONSTERS", "/manga/monsters/"),
    ("Zoro Novel", "/manga/one-piece-novel-zoro/"),
    ("OP in Love", "/manga/one-piece-in-love/"),
    ("Heroines", "/manga/one-piece-novel-heroines/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
