// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/colorizedmangas at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.colorizedmangas";
const NAME: &str = "Colorized Mangas";
const LANG: &str = "en";
const SITE: &str = "https://colorizedmangas.com";
const BASE: &str = "https://colorizedmangas.com";
const SLUG: &str = "colorizedmangas";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Colorized Mangas · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;

const LISTS: [[&str; 6]; 3] = [
    ["/","div.lib-color-view a[href], div.lib-bw-view a[href]",".","h3","img@src",""],
    ["/","div.lib-color-view a[href], div.lib-bw-view a[href]",".","h3","img@src",""],
    ["/","div.lib-color-view a[href], div.lib-bw-view a[href]",".","h3","img@src",""],
];
const INFO: [&str; 6] = ["aside h1","aside img@src","","aside p.border-t","",""];
const INDEX: [&str; 4] = ["div.space-y-4 section div.space-y-2 > a",".",".",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "main img[src*=pages]";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
