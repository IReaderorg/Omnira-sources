// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentaifc at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentaifc";
const NAME: &str = "HentaiFC";
const LANG: &str = "en";
const SITE: &str = "https://hentaifc.com";
const BASE: &str = "https://hentaifc.com";
const SLUG: &str = "hentaifc";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiFC · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    [
        "/{wpbare}",
        "#book_list .wrap_item",
        "h3.title a",
        "h3.title a",
        ".wrap_img img@data-src|src",
        "a.next.page-numbers",
    ],
    [
        "/{wpbare}",
        "#book_list .wrap_item",
        "h3.title a",
        "h3.title a",
        ".wrap_img img@data-src|src",
        "a.next.page-numbers",
    ],
    [
        "/?search={q}&search_by=title",
        "#book_list .wrap_item",
        "h3.title a",
        "h3.title a",
        ".wrap_img img@data-src|src",
        "a.next.page-numbers",
    ],
];
const INFO: [&str; 6] = [
    "h1.heading",
    ".thumbs .wrap_item img@data-src|src",
    ".d-cell.value.authors a.author",
    "",
    "",
    ".genres a[href*='/tag/']",
];
const INDEX: [&str; 4] = ["", "", "", ""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".thumbs .wrap_item img";
const ATTRIBUTES: &[&str] = &["data-src", "src"];
type ChoiceSet = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const CHOICES: &[ChoiceSet] = &[];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
