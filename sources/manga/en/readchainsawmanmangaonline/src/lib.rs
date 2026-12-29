// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readchainsawmanmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readchainsawmanmangaonline";
const NAME: &str = "Read Chainsaw Man Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww7.readchainsawman.com";
const BASE: &str = "https://ww7.readchainsawman.com";
const SLUG: &str = "readchainsawmanmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Chainsaw Man Manga Online · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Chainsaw Man", "/manga/chainsaw-man/"),
    ("17-21", "/manga/17-21-fujimoto-tatsuki-tanpenshuu/"),
    ("Fire Punch", "/manga/fire-punch/"),
    ("Nayuta", "/manga/yogen-no-nayuta/"),
    ("Look Back", "/manga/look-back/"),
    ("Light Novel", "/manga/chainsaw-man-buddy-stories/"),
    ("Colored", "/manga/chainsaw-man-colored/"),
    ("Listen to Song", "/manga/futsuu-ni-kiite-kure/"),
    ("Goodbye, Eri", "/manga/sayonara-eri-goodbye-eri/"),
    ("22-26", "/manga/22-26-fujimoto-tatsuki-tanpenshuu/"),
    ("Chainsaw Man Colored", "/manga/chainsaw-man-colored/"),
    (
        "Chainsaw Man: Buddy Stories",
        "/manga/chainsaw-man-buddy-stories/",
    ),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
