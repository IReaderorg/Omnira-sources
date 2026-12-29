// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/shonenjumpplus and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.shonenjumpplus";
const NAME: &str = "Shonen Jump+";
const LANG: &str = "ja";
const SITE: &str = "https://shonenjumpplus.com";
const BASE: &str = "https://shonenjumpplus.com";
const SLUG: &str = "shonenjumpplus";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Shonen Jump+ · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[];
const GROUPS: &[(&str, &[&str])] = &[
    ("ジャンプ＋連載一覧", &[""]),
    ("ジャンプ＋読切シリーズ", &["/oneshot"]),
    ("連載終了作品", &["/finished"]),
    ("雑誌", &["magazines"]),
];
const MAGAZINES: &[(&str, &str)] = &[
    ("13933686331636289886", "週刊少年ジャンプ"),
    ("3270296674393059011", "ジャンプSQ."),
    ("3270296674393024344", "ウルトラジャンプ"),
];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
