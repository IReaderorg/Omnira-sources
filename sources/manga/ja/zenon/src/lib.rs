// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/zenon and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.zenon";
const NAME: &str = "Zenon";
const LANG: &str = "ja";
const SITE: &str = "https://comic-zenon.com";
const BASE: &str = "https://comic-zenon.com";
const SLUG: &str = "zenon";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Zenon · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "12207421983695504181",
    "12207421983695504182",
    "12207421983695504186",
    "12207421983695504189",
    "12207421983695504190",
    "12207421983695504198",
    "12207421983695504201",
    "10834108156697286365",
    "10834108156697286367",
    "10834108156697286369",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載作品", DEFAULT),
    ("読切作品", &["10834108156697286370"]),
    ("漫画賞", &["14079602755177733270"]),
    ("アングラ・麻薬・ドラッグ", &["Genre:2550912965876210064"]),
    ("怪異・ホラー・ミステリー", &["Genre:2550912965876210087"]),
    ("サスペンス", &["Genre:2550912965876210090"]),
    ("いじめ・復讐", &["Genre:2550912965876210101"]),
    ("お仕事", &["Genre:2550912965876210110"]),
    ("医療", &["Genre:2550912965876210117"]),
    ("スポーツ", &["Genre:2550912965876210128"]),
    ("文化系スポ根", &["Genre:2550912965876210140"]),
    ("グルメ", &["Genre:2550912965876210143"]),
    ("日常", &["Genre:2550912965876210150"]),
    ("ラブコメ", &["Genre:2550912965876210156"]),
    ("バトル", &["Genre:2550912965876210160"]),
    ("推し", &["Genre:2550912965876210168"]),
    ("ヒューマンドラマ", &["Genre:2550912965876210181"]),
    ("男性向け異世界", &["Genre:2550912965876210184"]),
    ("女性向け異世界", &["Genre:2550912965876210188"]),
    ("男性向け歴史", &["Genre:2550912965876210190"]),
    ("女性向け歴史", &["Genre:2550912965876210194"]),
    ("大人向け恋愛", &["Genre:2550912965876210204"]),
    ("若年向け恋愛", &["Genre:2550912965876210217"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
