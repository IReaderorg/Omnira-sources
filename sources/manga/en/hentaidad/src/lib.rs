// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/hentaidad at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.hentaidad";
const NAME: &str = "HentaiDad";
const LANG: &str = "en";
const SITE: &str = "https://hentaidad.com";
const BASE: &str = "https://hentaidad.com";
const SLUG: &str = "hentaidad";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiDad · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/trending{pathpage}",".archive-grid article.archive-card","a.archive-card-link",".archive-card-title","img@src","a.pagination-direction[rel=next]"],
    ["/images{pathpage}",".archive-grid article.archive-card","a.archive-card-link",".archive-card-title","img@src","a.pagination-direction[rel=next]"],
    ["/search{pathpage}?q={q}",".archive-grid article.archive-card","a.archive-card-link",".archive-card-title","img@src","a.pagination-direction[rel=next]"],
];
const INFO: [&str; 6] = ["header.post-header h1","#premium-gallery a.post-gallery-item img@src","",".post-description > div","",".post-tags a"];
const INDEX: [&str; 4] = ["$one","","header.post-header h1",".post-meta time@datetime"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#premium-gallery a.post-gallery-item";
const ATTRIBUTES: &[&str] = &["href"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
