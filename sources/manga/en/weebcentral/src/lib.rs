// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/weebcentral at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.weebcentral";
const NAME: &str = "Weeb Central";
const LANG: &str = "en";
const SITE: &str = "https://weebcentral.com";
const BASE: &str = "https://weebcentral.com";
const SLUG: &str = "weebcentral";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Weeb Central · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    [
        "/search/data?text=&sort=Popularity&order=Descending&official=Any&anime=Any&adult=Any&limit=32&offset={offset}&display_mode=Full%20Display",
        "article > section > a",
        ".",
        "div:not([class]):last-child",
        "source@srcset",
        "button",
    ],
    [
        "/search/data?text=&sort=Latest%20Updates&order=Descending&official=Any&anime=Any&adult=Any&limit=32&offset={offset}&display_mode=Full%20Display",
        "article > section > a",
        ".",
        "div:not([class]):last-child",
        "source@srcset",
        "button",
    ],
    [
        "/search/data?text={q}&sort=Popularity&order=Descending&official=Any&anime=Any&adult=Any&limit=32&offset={offset}&display_mode=Full%20Display",
        "article > section > a",
        ".",
        "div:not([class]):last-child",
        "source@srcset",
        "button",
    ],
];
const INFO: [&str; 6] = ["h1", "source@srcset", "", "", "", ""];
const INDEX: [&str; 4] = [
    "div[x-data] > a",
    ".",
    "span.flex > span",
    "time[datetime]@datetime",
];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "section[x-data~=scroll] > img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const CHOICES: &[ChoiceSet] = &[];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
