// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/kaliscansorg at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.kaliscansorg";
const NAME: &str = "KaliScans.org (unoriginal)";
const LANG: &str = "en";
const SITE: &str = "https://kaliscans.org";
const BASE: &str = "https://kaliscans.org";
const SLUG: &str = "kaliscansorg";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "KaliScans.org (unoriginal) · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/popular?page={n}","div.book-item","h3 a[href]","h3 a[href]",".thumb img@data-src",".paginator a.active ~ a.btn"],
    ["/latest?page={n}","div.book-item","h3 a[href]","h3 a[href]",".thumb img@data-src",".paginator a.active ~ a.btn"],
    ["/search?q={q}&status=all&sort=views&page={n}","div.book-item","h3 a[href]","h3 a[href]",".thumb img@data-src",".paginator a.active ~ a.btn"],
];
const INFO: [&str; 6] = [".book-info .name h1","#cover img@data-src","",".summary .content","",""];
const INDEX: [&str; 4] = ["#chapter-list li a",".",".chapter-title",".chapter-update"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#chapter-images img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
