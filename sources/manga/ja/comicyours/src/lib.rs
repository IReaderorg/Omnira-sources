// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicyours and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicyours";
const NAME: &str = "Comic Y-OURs";
const LANG: &str = "ja";
const SITE: &str = "https://comic-y-ours.com";
const BASE: &str = "https://comic-y-ours.com";
const SLUG: &str = "comicyours";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Y-OURs · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "2551460909784457710",
    "2551460909784457714",
    "2551460909784457715",
];
const GROUPS: &[(&str, &[&str])] = &[("すべて", DEFAULT), ("読切作品", &["2551460909784457719"])];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
