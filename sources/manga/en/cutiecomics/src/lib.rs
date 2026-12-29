// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/cutiecomics at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.cutiecomics";
const NAME: &str = "Cutie Comics";
const LANG: &str = "en";
const SITE: &str = "https://cutiecomics.com";
const BASE: &str = "https://cutiecomics.com";
const SLUG: &str = "cutiecomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Cutie Comics · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/page/{n}","#dle-content > div.w25","strong.field-content > a","strong.field-content > a","a > img@src",".navigation > a > i.fa-angle-right"],
    ["/page/{n}","#dle-content > div.w25","strong.field-content > a","strong.field-content > a","a > img@src",".navigation > a > i.fa-angle-right"],
    ["/index.php?do=search","#dle-content > div.w25","strong.field-content > a","strong.field-content > a","a > img@src",".navigation > a > i.fa-angle-right"],
];
const INFO: [&str; 6] = ["h1#page-title","div.galery > img@src","","","","h3.field-label ~ span"];
const INDEX: [&str; 4] = ["$one","","h1#page-title",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.galery > img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
