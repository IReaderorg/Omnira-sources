// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentaihere at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentaihere";
const NAME: &str = "HentaiHere";
const LANG: &str = "en";
const SITE: &str = "https://hentaihere.com";
const BASE: &str = "https://hentaihere.com";
const SLUG: &str = "hentaihere";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiHere · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/browse/most-viewed","article.card[data-card]","a","h3","img@src","a[rel=next]"],
    ["/browse/newest/page-{n}","article.card[data-card]","a","h3","img@src","a[rel=next]"],
    ["/search?q={q}&page={n}","article.card[data-card]","a","h3","img@src","a[rel=next]"],
];
const INFO: [&str; 6] = ["h1#book-title","meta[property='og:image']@content","","","","ul[aria-label=Tags] a"];
const INDEX: [&str; 4] = ["#preview-chapter option","",".",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[
    ("category", "category", &[("Adult", "34"), ("Anal", "7"), ("Beastiality", "372"), ("Big Breasts", "20"), ("Comedy", "43"), ("Compilation", "46"), ("Doujinshi", "42"), ("Ecchi", "40"), ("Fantasy", "6"), ("Futanari", "14"), ("Guro", "302"), ("Harem", "31"), ("Incest", "15"), ("Isekai (Otherworld)", "2650"), ("Korean Comic", "2158"), ("Licensed", "50"), ("Lolicon", "17"), ("Mecha", "30"), ("No Penetration", "2503"), ("Oneshot", "33"), ("Rape", "23"), ("Reverse Harem", "567"), ("Romance", "41"), ("Scat", "432"), ("School Life", "48"), ("Sci-fi", "5"), ("Serialized", "32"), ("Shotacon", "44"), ("Tragedy", "49"), ("Uncensored", "47"), ("Yaoi", "27"), ("Yuri", "28")]),
    ("status", "status", &[("Ongoing", "ongoing"), ("Completed", "completed")]),
    ("alphabet", "alphabet", &[("#", "0-9")]),
    ("sort", "sort", &[("Newest", "newest"), ("Most Read", "most-viewed"), ("Highest Rated", "top-rated"), ("Top Yesterday", "yesterday"), ("Top Last Week", "last-week"), ("Top Last Month", "last-month"), ("A to Z", "alphabetical")]),
];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
