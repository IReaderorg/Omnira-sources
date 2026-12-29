// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/ninkocomics at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.ninkocomics";
const NAME: &str = "Ninko Comics";
const LANG: &str = "en";
const SITE: &str = "https://ninkocomics.com";
const BASE: &str = "https://ninkocomics.com";
const SLUG: &str = "ninkocomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ninko Comics · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/comics/?sort=popular","a.rk-poster[href^='/comic/']",".","span.line-clamp-2","img@src",""],
    ["/comics/?sort=latest","a.rk-poster[href^='/comic/']",".","span.line-clamp-2","img@src",""],
    ["/search/?q={q}","a.rk-poster[href^='/comic/']",".","span.line-clamp-2","img@src",""],
];
const INFO: [&str; 6] = ["h1","","","[data-clamp]","",""];
const INDEX: [&str; 4] = ["li[data-chapter-id] > a:not([data-unlock])",".","span.min-w-0 > span","[data-percent-label]@title"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[
    ("sort", "Order", &[("Latest update", "latest"), ("Most read", "popular"), ("Newest", "new"), ("A-Z", "title")]),
    ("genre", "Genre", &[("Action", "action"), ("Adventure", "adventure"), ("Comedy", "comedy"), ("Crime", "crime"), ("Drama", "drama"), ("Fantasy", "fantasy"), ("Harem", "harem"), ("Historical", "historical"), ("Horror", "horror"), ("Isekai", "isekai"), ("Martial Arts", "martial-arts"), ("Mature", "mature"), ("Murim", "murim"), ("Mystery", "mystery"), ("Sci-Fi", "sci-fi"), ("Slice of Life", "slice-of-life"), ("Sports", "sports"), ("Superhero", "superhero"), ("Tragedy", "tragedy"), ("Wuxia", "wuxia")]),
    ("status", "Status", &[("Ongoing", "ongoing"), ("Completed", "completed"), ("Hiatus", "hiatus"), ("Dropped", "dropped")]),
];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
