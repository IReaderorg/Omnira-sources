// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangafreak at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangafreak";
const NAME: &str = "Mangafreak";
const LANG: &str = "en";
const SITE: &str = "https://ww3.mangafreak.me";
const BASE: &str = "https://ww3.mangafreak.me";
const SLUG: &str = "mangafreak";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangafreak · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/Genre/All/{n}","div.ranking_item","a","a","img@src","a.next_p"],
    ["/Latest_Releases/{n}","div.latest_releases_item","a","a","img@src","a.next_p"],
    ["/Find/{q}","div.manga_search_item, div.mangaka_search_item","h3 a, h5 a","h3 a, h5 a","img@src",""],
];
const INFO: [&str; 6] = ["div.manga_series_data h5","div.manga_series_image img@src","div.manga_series_data > div:nth-child(4)","div.manga_series_description p","div.manga_series_data > div:nth-child(3)","div.series_sub_genre_list a"];
const INDEX: [&str; 4] = ["div.manga_series_list tr:has(a)","a","td:first-child","td:nth-child(2)"];
const REVERSE: bool = false;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "img#gohere[src]";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
