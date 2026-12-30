// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/manhuaplustop at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.manhuaplustop";
const NAME: &str = "ManhuaPlus.top";
const LANG: &str = "en";
const SITE: &str = "https://manhuaplus.top";
const BASE: &str = "https://manhuaplus.top";
const SLUG: &str = "manhuaplustop";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ManhuaPlus.top · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    [
        "/all-manga/{n}/?sort=views",
        "div.items div.item",
        "h3 a",
        "h3 a",
        "div.image img@data-original|src",
        "ul.pagination li.active + li",
    ],
    [
        "/all-manga/{n}/?sort=latest-updated",
        "div.items div.item",
        "h3 a",
        "h3 a",
        "div.image img@data-original|src",
        "ul.pagination li.active + li",
    ],
    [
        "/search/{n}/?keyword={q}",
        "div.items div.item",
        "h3 a",
        "h3 a",
        "div.image img@data-original|src",
        "ul.pagination li.active + li",
    ],
];
const INFO: [&str; 6] = [
    "article#item-detail h1.title-detail",
    "div.col-image img@data-original|src",
    "li.author p.col-xs-8 a",
    "div.detail-content p",
    "li.status p.col-xs-8",
    "li.kind p.col-xs-8 a",
];
const INDEX: [&str; 4] = [
    "div.list-chapter li.row:not(.heading)",
    "a",
    "a",
    "div.col-xs-4",
];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.page-chapter > img";
const ATTRIBUTES: &[&str] = &["data-original", "src"];
type ChoiceSet = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const CHOICES: &[ChoiceSet] = &[];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
