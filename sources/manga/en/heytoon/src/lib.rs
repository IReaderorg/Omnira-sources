// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/heytoon at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.heytoon";
const NAME: &str = "ToonHey";
const LANG: &str = "en";
const SITE: &str = "https://toonhey.net";
const BASE: &str = "https://toonhey.net";
const SLUG: &str = "heytoon";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "ToonHey · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/","section[class*=slider] a",".",".","img:not([alt=badge])@data-src",""],
    ["/en/genres?orderBy=latest{page}","div[class*=comicItem] a",".","img:not([alt=badge])@title","img:not([alt=badge])@data-src",".wp-pagenavi .nextpostslink"],
    ["/api/complete-search?keyword={q}","div[class*=comicItem] a",".","img:not([alt=badge])@title","img:not([alt=badge])@data-src",".wp-pagenavi .nextpostslink"],
];
const INFO: [&str; 6] = ["#titleSubWrapper h1.titCon","meta[property='og:image']@content","","#modal_detail .cont_area p","","#modal_detail a[href*=genres]"];
const INDEX: [&str; 4] = [".episodeListConPC a#episodeItemCon",".",".comicInfo p.episodeStitle",".comicInfo .episodeDate"];
const REVERSE: bool = false;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#comicContent img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
