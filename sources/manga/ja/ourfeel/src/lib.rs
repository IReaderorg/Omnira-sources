// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/ourfeel and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.ourfeel";
const NAME: &str = "Our Feel";
const LANG: &str = "ja";
const SITE: &str = "https://ourfeel.jp";
const BASE: &str = "https://ourfeel.jp";
const SLUG: &str = "ourfeel";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Our Feel · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "2550668105997034151",
    "2550668105997034166",
    "2550912965173938828",
    "2550668105997034155",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("作品一覧", DEFAULT),
    ("OUR FEEL作品", &["2550668105997034151"]),
    ("SNS", &["2550668105997034166"]),
    ("読切", &["2550668105997034159"]),
    ("出張掲載", &["2550912965173938828"]),
    ("終了作品", &["2550668105997034155"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
