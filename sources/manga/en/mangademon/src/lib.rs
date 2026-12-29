// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangademon at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangademon";
const NAME: &str = "Manga Demon";
const LANG: &str = "en";
const SITE: &str = "https://demonicscans.org";
const BASE: &str = "https://demonicscans.org";
const SLUG: &str = "mangademon";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Demon · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/advanced.php?list={n}&status=all&orderby=VIEWS%20DESC","div#advanced-content > div.advanced-element","a","h1","img@src","div.pagination > ul > a > li|Next"],
    ["/lastupdates.php?list={n}","div#updates-container > div.updates-element:not(:has(.toffee-badge))","div.updates-element-info a","div.updates-element-info a","div.thumb img@src","div.pagination > ul > a > li|Next"],
    ["/search.php?manga={q}","body > a[href]",".","div.seach-right > div","img@src",""],
];
const INFO: [&str; 6] = ["h1.big-fat-titles","div#manga-page img@src","","div#manga-info-rightColumn > div > div.white-font","","div.genres-list > li"];
const INDEX: [&str; 4] = ["div#chapters-list a.chplinks",".",".","span"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div > img.imgholder";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
