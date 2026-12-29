// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/comicdays and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.comicdays";
const NAME: &str = "Comic Days";
const LANG: &str = "ja";
const SITE: &str = "https://comic-days.com";
const BASE: &str = "https://comic-days.com";
const SLUG: &str = "comicdays";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Days · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &[
    "13932016480029138639",
    "13932016480029138640",
    "13932016480029138641",
    "13932016480029138642",
    "13932016480029138643",
    "13932016480029138644",
    "13932016480029138645",
    "13932016480029255192",
];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載作品一覧", DEFAULT),
    ("メディア化", &["Genre:3269754496379892693"]),
    ("恋愛", &["Genre:3269754496379892700"]),
    ("ラブコメ", &["Genre:3269754496379892701"]),
    ("コメディ・ギャグ", &["Genre:3269754496379892706"]),
    ("サスペンス", &["Genre:3269754496379892707"]),
    ("アクション", &["Genre:3269754496379892708"]),
    ("歴史・時代", &["Genre:3269754496379892709"]),
    ("日常", &["Genre:3269754496379892710"]),
    ("ヒューマンドラマ", &["Genre:3269754496379892711"]),
    ("異世界・転生", &["Genre:3269754496379892712"]),
    ("家族", &["Genre:3269754496379892713"]),
    ("結婚・育児", &["Genre:3269754496379892714"]),
    ("浮気・不倫", &["Genre:3269754496379892715"]),
    ("ヤンキー・裏社会", &["Genre:3269754496379892716"]),
    ("サバイバル", &["Genre:3269754496379892717"]),
    ("お色気", &["Genre:3269754496379892720"]),
    ("青春・スポーツ", &["Genre:3269754496379892723"]),
    ("SF", &["Genre:3269754496379892724"]),
    ("ショート・4コマ", &["Genre:3269754496379892725"]),
    ("仕事", &["Genre:3269754496379892726"]),
    ("医療", &["Genre:3269754496379892727"]),
    ("教養・社会問題", &["Genre:3269754496379892728"]),
    ("芸術", &["Genre:3269754496379892737"]),
    ("グルメ", &["Genre:3269754496379892740"]),
    ("軍事・警察", &["Genre:3269754496379892741"]),
    ("実話・エッセイ", &["Genre:3269754496379892747"]),
    ("動物・ねこ", &["Genre:3269754496379892748"]),
    ("BL", &["Genre:3269754496379892749"]),
    ("百合", &["Genre:3269754496379892750"]),
    ("続編・スピンオフ", &["Genre:3269754496379892753"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
