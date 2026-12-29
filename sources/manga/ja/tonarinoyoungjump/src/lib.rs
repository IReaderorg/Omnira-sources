// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/tonarinoyoungjump and lib-multisrc/gigaviewer.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.tonarinoyoungjump";
const NAME: &str = "Tonari no Young Jump";
const LANG: &str = "ja";
const SITE: &str = "https://tonarinoyj.jp";
const BASE: &str = "https://tonarinoyj.jp";
const SLUG: &str = "tonarinoyoungjump";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Tonari no Young Jump · ja · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DEFAULT: &[&str] = &["3269632237330951493", "3269632237330951504"];
const GROUPS: &[(&str, &[&str])] = &[
    ("連載中", DEFAULT),
    (
        "読切",
        &[
            "3269632237330951514",
            "3269632237330951522",
            "10834108156636443058",
        ],
    ),
    ("出張作品", &["3269632237330951523", "3269632237330951526"]),
    ("アクション", &["Genre:2550912966013206559"]),
    ("日常/コメディ", &["Genre:2550912966013206575"]),
    ("セクシー", &["Genre:2550912966013206580"]),
    ("ファンタジー", &["Genre:2550912966013206593"]),
    ("グルメ", &["Genre:2550912966013206600"]),
    ("ホラー/ミステリー", &["Genre:2550912966013206611"]),
    ("復讐", &["Genre:2550912966013206615"]),
    ("スポ根", &["Genre:2550912966013206624"]),
    ("異世界", &["Genre:2550912966013206635"]),
];
const MAGAZINES: &[(&str, &str)] = &[];

#[path = "../../../../../templates/mihon_gigaviewer/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
