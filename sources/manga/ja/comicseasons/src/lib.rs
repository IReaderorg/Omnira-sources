// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicseasons and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicseasons";
const NAME: &str = "Comic Seasons";
const LANG: &str = "ja";
const SITE: &str = "https://comic-seasons.com";
const BASE: &str = "https://comic-seasons.com";
const SLUG: &str = "comicseasons";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Seasons · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &["2550912964592144518"];
const GROUPS: &[(&str, &[&str])] = &[
    ("作品一覧", DEFAULT),
    ("原作小説試し読み", &["2550912964592144524"]),
    ("溺愛系", &["Genre:2550912964583261787"]),
    ("逆転系", &["Genre:2550912964583261798"]),
    ("日常系", &["Genre:2550912964583261807"]),
    ("ファンタジー", &["Genre:2550912964583261815"]),
    ("BL", &["Genre:2550912964583261826"]),
    ("イッキヨミ", &["Genre:2550912964583261831"]),
    ("毎週更新", &["Genre:2550912964583261841"]),
    ("完結", &["Genre:2550912964583261851"]),
    ("メディア化", &["Genre:2550912964583261853"]),
    ("コミカライズ", &["Genre:2550912964583261855"]),
    ("受賞作", &["Genre:2550912964583261858"]),
    ("話題作", &["Genre:2550912964583261866"]),
    ("読み切り", &["Genre:2550912964583261867"]),
    ("一途", &["Genre:2550912964583261871"]),
    ("ヤンデレ", &["Genre:2550912964583261881"]),
    ("片想い", &["Genre:2550912964583261887"]),
    ("両想い", &["Genre:2550912964583261894"]),
    ("ドロドロ", &["Genre:2550912964583261897"]),
    ("シリアス", &["Genre:2550912964583261906"]),
    ("復讐", &["Genre:2550912964583261912"]),
    ("不倫", &["Genre:2550912964583261921"]),
    ("浮気", &["Genre:2550912964583261922"]),
    ("モラハラ", &["Genre:2550912964583261931"]),
    ("シンデレラ", &["Genre:2550912964583261933"]),
    ("ハイスペ", &["Genre:2550912964583261939"]),
    ("元カレ", &["Genre:2550912964583261946"]),
    ("イケメン", &["Genre:2550912964583261948"]),
    ("偽装", &["Genre:2550912964583261952"]),
    ("結婚", &["Genre:2550912964583261957"]),
    ("和風", &["Genre:2550912964583261964"]),
    ("再会", &["Genre:2550912964583261965"]),
    ("ギャップ", &["Genre:2550912964583261966"]),
    ("悪役令嬢", &["Genre:2550912964583261973"]),
    ("ループ", &["Genre:2550912964583261978"]),
    ("モフモフ", &["Genre:2550912964583261986"]),
    ("家族", &["Genre:2550912964583261995"]),
];
const MAGAZINES: &[(&str, &str)] = &[

];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
