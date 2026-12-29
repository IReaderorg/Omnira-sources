// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentaipill at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentaipill";
const NAME: &str = "HentaiPill";
const LANG: &str = "en";
const SITE: &str = "https://hentaipill.com";
const BASE: &str = "https://hentaipill.com";
const SLUG: &str = "hentaipill";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiPill · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/popular{pathpage}","div.galleries-list > div.gallery-item","a[href*='/gallery/']","span","img.lazy@data-src","ul.pagination a[rel=next]"],
    ["/language/english{pathpage}","div.galleries-list > div.gallery-item","a[href*='/gallery/']","span","img.lazy@data-src","ul.pagination a[rel=next]"],
    ["/search?q={q}&page={n}","div.galleries-list > div.gallery-item","a[href*='/gallery/']","span","img.lazy@data-src","ul.pagination a[rel=next]"],
];
const INFO: [&str; 6] = ["div.reading-page-header h1","button.js-button-favorite@data-cover","","","",""];
const INDEX: [&str; 4] = ["$one","","div.reading-page-header h1",""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "div.reading-pages-content img.lazy";
const ATTRIBUTES: &[&str] = &["data-src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
