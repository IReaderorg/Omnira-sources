// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/feelweb and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.feelweb";
const NAME: &str = "Feel Web";
const LANG: &str = "ja";
const SITE: &str = "https://feelweb.jp";
const BASE: &str = "https://feelweb.jp";
const SLUG: &str = "feelweb";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Feel Web · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "3269754496312166681",
    "3269754496312166688",
    "3269754496312166692",
    "3269754496312166700",
    "3269754496312166718",
    "3269754496312166727",
    "3269754496312166710",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("作品一覧", DEFAULT),
    (
        "FEEL YOUNG",
        &["3269754496312166681", "3269754496312166688"],
    ),
    ("マンガJam", &["3269754496312166692", "3269754496312166700"]),
    ("onBLUE", &["3269754496312166718", "3269754496312166727"]),
    ("SHODENSHA COMICS", &["3269754496312166710"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
