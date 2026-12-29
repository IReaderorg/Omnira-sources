// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangapill at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangapill";
const NAME: &str = "MangaPill";
const LANG: &str = "en";
const SITE: &str = "https://mangapill.com";
const BASE: &str = "https://mangapill.com";
const SLUG: &str = "mangapill";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaPill · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/",".grid > div:not([class])","a[href^='/manga/']","div.line-clamp-2","img@data-src",""],
    ["/chapters",".grid > div:not([class])","a[href^='/manga/']","div.line-clamp-2","img@data-src",""],
    ["/search?page={n}&q={q}",".grid > div:not([class])","a[href^='/manga/']","div.line-clamp-2","img@data-src","a.btn.btn-sm"],
];
const INFO: [&str; 6] = ["$slug","div.container > div:first-child > div:first-child > img@data-src","","div.container > div:first-child > div:last-child > div:nth-child(2) > p","div.container > div:first-child > div:last-child > div:nth-child(3) > div:nth-child(2) > div","a[href*=genre]"];
const INDEX: [&str; 4] = ["#chapters > div > a",".",".",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "picture img";
const ATTRIBUTES: &[&str] = &["data-src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[
    ("status", "Status", &[("Publishing", "publishing"), ("Finished", "finished"), ("On Hiatus", "on hiatus"), ("Discontinued", "discontinued"), ("Not yet Published", "not yet published")]),
    ("type", "Type", &[("Manga", "manga"), ("Novel", "novel"), ("One-Shot", "one-shot"), ("Doujinshi", "doujinshi"), ("Manhwa", "manhwa"), ("Manhua", "manhua"), ("Oel", "oel")]),
    ("genre", "Genre 1", &[("Action", "Action"), ("Adventure", "Adventure"), ("Cars", "Cars"), ("Comedy", "Comedy"), ("Dementia", "Dementia"), ("Demons", "Demons"), ("Drama", "Drama"), ("Ecchi", "Ecchi"), ("Fantasy", "Fantasy"), ("Game", "Game"), ("Harem", "Harem"), ("Hentai", "Hentai"), ("Historical", "Historical"), ("Horror", "Horror"), ("Josei", "Josei"), ("Kids", "Kids"), ("Magic", "Magic"), ("Martial Arts", "Martial Arts"), ("Mecha", "Mecha"), ("Military", "Military"), ("Music", "Music"), ("Mystery", "Mystery"), ("Parody", "Parody"), ("Police", "Police"), ("Psychological", "Psychological"), ("Romance", "Romance"), ("Samurai", "Samurai"), ("School", "School"), ("Sci-Fi", "Sci-Fi"), ("Seinen", "Seinen"), ("Shoujo", "Shoujo"), ("Shoujo Ai", "Shoujo Ai"), ("Shounen", "Shounen"), ("Shounen Ai", "Shounen Ai"), ("Slice of Life", "Slice of Life"), ("Space", "Space"), ("Sports", "Sports"), ("Super Power", "Super Power"), ("Supernatural", "Supernatural"), ("Thriller", "Thriller"), ("Vampire", "Vampire"), ("Yaoi", "Yaoi"), ("Yuri", "Yuri")]),
    ("genre:2", "Genre 2", &[("Action", "Action"), ("Adventure", "Adventure"), ("Cars", "Cars"), ("Comedy", "Comedy"), ("Dementia", "Dementia"), ("Demons", "Demons"), ("Drama", "Drama"), ("Ecchi", "Ecchi"), ("Fantasy", "Fantasy"), ("Game", "Game"), ("Harem", "Harem"), ("Hentai", "Hentai"), ("Historical", "Historical"), ("Horror", "Horror"), ("Josei", "Josei"), ("Kids", "Kids"), ("Magic", "Magic"), ("Martial Arts", "Martial Arts"), ("Mecha", "Mecha"), ("Military", "Military"), ("Music", "Music"), ("Mystery", "Mystery"), ("Parody", "Parody"), ("Police", "Police"), ("Psychological", "Psychological"), ("Romance", "Romance"), ("Samurai", "Samurai"), ("School", "School"), ("Sci-Fi", "Sci-Fi"), ("Seinen", "Seinen"), ("Shoujo", "Shoujo"), ("Shoujo Ai", "Shoujo Ai"), ("Shounen", "Shounen"), ("Shounen Ai", "Shounen Ai"), ("Slice of Life", "Slice of Life"), ("Space", "Space"), ("Sports", "Sports"), ("Super Power", "Super Power"), ("Supernatural", "Supernatural"), ("Thriller", "Thriller"), ("Vampire", "Vampire"), ("Yaoi", "Yaoi"), ("Yuri", "Yuri")]),
    ("genre:3", "Genre 3", &[("Action", "Action"), ("Adventure", "Adventure"), ("Cars", "Cars"), ("Comedy", "Comedy"), ("Dementia", "Dementia"), ("Demons", "Demons"), ("Drama", "Drama"), ("Ecchi", "Ecchi"), ("Fantasy", "Fantasy"), ("Game", "Game"), ("Harem", "Harem"), ("Hentai", "Hentai"), ("Historical", "Historical"), ("Horror", "Horror"), ("Josei", "Josei"), ("Kids", "Kids"), ("Magic", "Magic"), ("Martial Arts", "Martial Arts"), ("Mecha", "Mecha"), ("Military", "Military"), ("Music", "Music"), ("Mystery", "Mystery"), ("Parody", "Parody"), ("Police", "Police"), ("Psychological", "Psychological"), ("Romance", "Romance"), ("Samurai", "Samurai"), ("School", "School"), ("Sci-Fi", "Sci-Fi"), ("Seinen", "Seinen"), ("Shoujo", "Shoujo"), ("Shoujo Ai", "Shoujo Ai"), ("Shounen", "Shounen"), ("Shounen Ai", "Shounen Ai"), ("Slice of Life", "Slice of Life"), ("Space", "Space"), ("Sports", "Sports"), ("Super Power", "Super Power"), ("Supernatural", "Supernatural"), ("Thriller", "Thriller"), ("Vampire", "Vampire"), ("Yaoi", "Yaoi"), ("Yuri", "Yuri")]),
];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
