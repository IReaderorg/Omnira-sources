// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicogyaaa and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicogyaaa";
const NAME: &str = "Comic Ogyaaa";
const LANG: &str = "ja";
const SITE: &str = "https://comic-ogyaaa.com";
const BASE: &str = "https://comic-ogyaaa.com";
const SLUG: &str = "comicogyaaa";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Ogyaaa · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &["2550912965179775890","2550912965179775891"];
const GROUPS: &[(&str, &[&str])] = &[
    ("作品一覧", DEFAULT),
    ("日常系", &["Genre:2550912965179776778"]),
    ("ファンタジー", &["Genre:2550912965179776774"]),
    ("ラブコメ", &["Genre:2550912965179776763"]),
    ("ギャグ", &["Genre:2550912965179776769"]),
    ("ヒューマンドラマ", &["Genre:2550912965179776783"]),
    ("アクション", &["Genre:2550912965179776779"]),
    ("ホラー・サスペンス", &["Genre:2550912965179776784"]),
];
const MAGAZINES: &[(&str, &str)] = &[

];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
