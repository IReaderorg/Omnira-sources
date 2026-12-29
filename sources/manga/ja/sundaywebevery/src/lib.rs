// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/sundaywebevery and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.sundaywebevery";
const NAME: &str = "Sunday Web Every";
const LANG: &str = "ja";
const SITE: &str = "https://www.sunday-webry.com";
const BASE: &str = "https://www.sunday-webry.com";
const SLUG: &str = "sundaywebevery";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Sunday Web Every · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "3269754496454696025",
    "3269754496454696029",
    "3269754496454696030",
    "3269754496454696040",
    "3269754496454696045",
    "3269754496454696049",
    "3269754496454696050",
    "3269754496576310217",
    "3269754496454696059",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載作品", DEFAULT),
    ("読切", &["3269754496400962241"]),
    ("夜サンデー", &[]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
