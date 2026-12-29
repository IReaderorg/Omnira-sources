// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/rawotaku and lib-multisrc/mangareader.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.rawotaku";
const NAME: &str = "Raw Otaku";
const LANG: &str = "ja";
const SITE: &str = "https://rawotaku.com";
const BASE: &str = "https://rawotaku.com";
const SLUG: &str = "rawotaku";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Raw Otaku · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const OPTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "sort",
        &[
            ("default", "default"),
            ("latest-updated", "latest-updated"),
            ("most-viewed", "most-viewed"),
            ("title-az", "title-az"),
            ("title-za", "title-za"),
        ],
    ),
    (
        "type",
        &[
            ("全て", "all"),
            ("Raw Manga", "Raw Manga"),
            ("BLコミック", "BLコミック"),
            ("TLコミック", "TLコミック"),
            ("オトナコミック", "オトナコミック"),
            ("女性マンガ", "女性マンガ"),
            ("少女マンガ", "少女マンガ"),
            ("少年マンガ", "少年マンガ"),
            ("青年マンガ", "青年マンガ"),
        ],
    ),
    (
        "status",
        &[
            ("全て", "all"),
            ("Publishing", "Publishing"),
            ("Finished", "Finished"),
        ],
    ),
    (
        "language",
        &[("全て", "all"), ("Japanese", "ja"), ("English", "en")],
    ),
    (
        "genre[]",
        &[
            ("All", ""),
            ("アクション", "55"),
            ("エッチ", "15706"),
            ("コメディ", "91"),
            ("ドラマ", "56"),
            ("ハーレム", "20"),
            ("ファンタジー", "1"),
            ("冒険", "54"),
            ("悪魔", "6820"),
            ("武道", "1064"),
            ("歴史的", "9600"),
            ("警察・特殊部隊", "6089"),
            ("車･バイク", "4329"),
            ("音楽", "473"),
            ("魔法", "1416"),
        ],
    ),
];

#[path = "../../../../../templates/mihon_mangareader/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
