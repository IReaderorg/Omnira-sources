// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/magcomi and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.magcomi";
const NAME: &str = "MAGCOMI";
const LANG: &str = "ja";
const SITE: &str = "https://magcomi.com";
const BASE: &str = "https://magcomi.com";
const SLUG: &str = "magcomi";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MAGCOMI · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &["2550689798442777403", "2550689798442777409"];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載中", DEFAULT),
    (
        "読切",
        &[
            "2550689798442777417",
            "2550689798442777419",
            "2550689798442777427",
        ],
    ),
    (
        "漫画賞・他",
        &["2550689798442777432", "2550689798442777435"],
    ),
    (
        "完結・休止",
        &["2550689798442777437", "2550689798442777447"],
    ),
    ("ファンタジー", &["Genre:3269754496757284079"]),
    ("SFアクション", &["Genre:3269754496757284092"]),
    ("男性向け「異世界」", &["Genre:3269754496757284093"]),
    ("女性向け「異世界」", &["Genre:3269754496757284105"]),
    ("ギャグ/コメディ", &["Genre:3269754496757284113"]),
    ("料理/グルメ", &["Genre:3269754496757284121"]),
    ("恋愛", &["Genre:3269754496757284122"]),
    ("BL", &["Genre:3269754496757284126"]),
    ("百合/GL", &["Genre:3269754496757284132"]),
    ("歴史/時代劇", &["Genre:3269754496757284140"]),
    (
        "ホラー/サスペンス/ミステリー",
        &["Genre:3269754496757284144"],
    ),
    ("エッセイ/日常", &["Genre:3269754496757284147"]),
    ("ヒューマンドラマ", &["Genre:3269754496757284148"]),
    ("学園/職業", &["Genre:3269754496757284151"]),
    ("自然/動物", &["Genre:3269754496757284155"]),
    ("スポーツ", &["Genre:3269754496757284157"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
