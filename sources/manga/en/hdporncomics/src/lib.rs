// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hdporncomics at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hdporncomics";
const NAME: &str = "HD Porn Comics";
const LANG: &str = "en";
const SITE: &str = "https://hdporncomics.com";
const BASE: &str = "https://hdporncomics.com";
const SLUG: &str = "hdporncomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HD Porn Comics · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/{wp}","div[id^=post-].hentry","a[href]","h2","img@src","a.next"],
    ["/{wp}?sort=update","div[id^=post-].hentry","a[href]","h2","img@src","a.next"],
    ["/{wp}","div[id^=post-].hentry","a[href]","h2","img@src","a.next"],
];
const INFO: [&str; 6] = ["h1","figure[itemprop=associatedMedia] img, img[src*='/cover/']@src","a[href*='/artist/'][rel=tag],a[href*='/manhwa_author/']","#summary","","a[href*='/tag/'][rel=tag]"];
const INDEX: [&str; 4] = ["#allChapters > div","a","a","span"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#imageContainer img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[
    ("type", "Type", &[("Manhwa", "Manhwa")]),
];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
