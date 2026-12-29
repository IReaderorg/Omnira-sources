// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/kuragebunch and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.kuragebunch";
const NAME: &str = "Kurage Bunch";
const LANG: &str = "ja";
const SITE: &str = "https://kuragebunch.com";
const BASE: &str = "https://kuragebunch.com";
const SLUG: &str = "kuragebunch";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Kurage Bunch · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "13933686331612818223",
    "316112896902234328",
    "316112896902234338",
    "316112896902234351",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("くらげバンチ", DEFAULT),
    ("読切", &["13933686331612818248"]),
    (
        "月刊コミックバンチ",
        &["316112896902234380", "316112896902234391"],
    ),
    (
        "KANATA",
        &[
            "14079602755178190495",
            "14079602755178190507",
            "14079602755178190520",
        ],
    ),
    ("ドラマ", &["Genre:3270375685434986756"]),
    ("グルメ", &["Genre:3270375685434986819"]),
    ("恋愛", &["Genre:3270375685434986861"]),
    ("エロス", &["Genre:3270375685434986895"]),
    ("コメディ", &["Genre:3270375685434986939"]),
    ("動物", &["Genre:3270375685434986972"]),
    ("エッセイ・ノンフィクション", &["Genre:3270375685434987001"]),
    ("ファンタジー", &["Genre:3270375685434987045"]),
    ("アクション", &["Genre:3270375685434987087"]),
    ("趣味", &["Genre:3270375685434987121"]),
    ("日常", &["Genre:3270375685434987160"]),
    ("ホラー", &["Genre:3270375685434987197"]),
    ("スポーツ", &["Genre:3270375685434987232"]),
    ("SF", &["Genre:3270375685434987276"]),
    ("歴史", &["Genre:2551460910062589035"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
