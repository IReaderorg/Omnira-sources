// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mymangalist at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mymangalist";
const NAME: &str = "MyMangaList";
const LANG: &str = "en";
const SITE: &str = "https://www5.mymangalist.org";
const BASE: &str = "https://www5.mymangalist.org";
const SLUG: &str = "mymangalist";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MyMangaList · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/advanced-search?content_type=Series&sort=popular&page={n}","[data-results-feed] a.cardish",".",".card-copy strong","img@src","[data-search-results-shell][data-next-page-url]:not([data-next-page-url=''])"],
    ["/advanced-search?content_type=Series&sort=newest&page={n}","[data-results-feed] a.cardish",".",".card-copy strong","img@src","[data-search-results-shell][data-next-page-url]:not([data-next-page-url=''])"],
    ["/advanced-search?content_type=Series&q={q}&page={n}","[data-results-feed] a.cardish",".",".card-copy strong","img@src","[data-search-results-shell][data-next-page-url]:not([data-next-page-url=''])"],
];
const INFO: [&str; 6] = ["h1.page-heading","section.hero img@src","","p.page-lead","",".genre-cluster .chip"];
const INDEX: [&str; 4] = ["","","",""];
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
