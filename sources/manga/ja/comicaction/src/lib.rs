// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicaction and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicaction";
const NAME: &str = "Comic Action";
const LANG: &str = "ja";
const SITE: &str = "https://comic-action.com";
const BASE: &str = "https://comic-action.com";
const SLUG: &str = "comicaction";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Action · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "14079602755641808866",
    "14079602755641808844",
    "14079602755641808862",
    "14079602755641808870",
    "14079602755641808869",
    "14079602755641808856",
    "14079602755641808865",
    "14079602755641808871",
    "10834108156759733726",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載作品", DEFAULT),
    ("漫画アクション", &["10834108156759733716"]),
    ("読切作品", &["10834108156759733722"]),
    ("キャンペーン", &["10834108156759733723"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
