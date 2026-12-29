// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/manhwa210 at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.manhwa210";
const NAME: &str = "Manhwa210";
const LANG: &str = "en";
const SITE: &str = "https://manhwa210.com";
const BASE: &str = "https://manhwa210.com";
const SLUG: &str = "manhwa210";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Manhwa210 · en · manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/search?sort=-views&page={n}","div.manga-vertical","div.p-2 a","div.p-2 a","",""],
    ["/search?sort=-updated_at&page={n}","div.manga-vertical","div.p-2 a","div.p-2 a","",""],
    ["/search?sort=-views&page={n}&filter%5Bname%5D={q}","div.manga-vertical","div.p-2 a","div.p-2 a","",""],
];
const INFO: [&str; 6] = ["span.grow.text-lg","","","","",""];
const INDEX: [&str; 4] = ["ul.overflow-y-auto > a[href*='/manga/']",".","span.text-ellipsis","span.timeago@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.text-center > img.lazy";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
