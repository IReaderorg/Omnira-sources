// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicearthstar and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicearthstar";
const NAME: &str = "Comic Earth Star";
const LANG: &str = "ja";
const SITE: &str = "https://comic-earthstar.com";
const BASE: &str = "https://comic-earthstar.com";
const SLUG: &str = "comicearthstar";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Earth Star · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "14079602755185553136",
    "14079602755185553138",
    "14079602755185553142",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("すべて", DEFAULT),
    ("連載中", &["14079602755185553136"]),
    ("連載終了", &["14079602755185553138"]),
    ("読切作品", &["14079602755185553142"]),
    ("コミカライズ", &["Genre:12207421983825514342"]),
    ("オリジナル", &["Genre:12207421983825514347"]),
    ("青年", &["Genre:12207421983825514353"]),
    ("女性", &["Genre:12207421983825514356"]),
    ("アニメ化", &["Genre:12207421983825514357"]),
    ("ファンタジー", &["Genre:12207421983825514361"]),
    ("アクション・バトル", &["Genre:12207421983825514365"]),
    ("恋愛", &["Genre:12207421983825514369"]),
    ("ホラー・ミステリー", &["Genre:12207421983825514370"]),
    ("日常", &["Genre:12207421983825514371"]),
    ("歴史・時代", &["Genre:12207421983825514374"]),
    ("スポーツ", &["Genre:12207421983825514379"]),
    ("グルメ", &["Genre:12207421983825514385"]),
    ("開発・開拓", &["Genre:12207421983825514389"]),
    ("動物", &["Genre:12207421983825514390"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
