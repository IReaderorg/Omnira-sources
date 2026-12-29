// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/myadultcomics at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.myadultcomics";
const NAME: &str = "MyAdultComics";
const LANG: &str = "en";
const SITE: &str = "https://myadultcomics.com";
const BASE: &str = "https://myadultcomics.com";
const SLUG: &str = "myadultcomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MyAdultComics · en · manga";
const MATURE: bool = true;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/index.php?page={n}","td.list_container","p.text_container > a","p.text_container > a","img.fon_pic_img@src","td.tbl_page a|>>"],
    ["/index.php?page={n}","td.list_container","p.text_container > a","p.text_container > a","img.fon_pic_img@src","td.tbl_page a|>>"],
    ["/index.php?name={q}&search=yes&page={n}","td.list_container","p.text_container > a","p.text_container > a","img.fon_pic_img@src","td.tbl_page a|>>"],
];
const INFO: [&str; 6] = ["h1#TOP","","","","",""];
const INDEX: [&str; 4] = ["$one","","h1#TOP",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
