// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangamob at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangamob";
const NAME: &str = "Comivex";
const LANG: &str = "en";
const SITE: &str = "https://comivex.com";
const BASE: &str = "https://comivex.com";
const SLUG: &str = "mangamob";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comivex · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/explore/?sort_by=Views&results={n}&ajax=1","article.manga-card","a.card-cover",".card-title a","img@src",""],
    ["/latest/","article.u-card","a.u-card__title","a.u-card__title@title","img.u-card__img@src",""],
    ["/explore/?search={q}&genre_included=&sort_by=Views&status=&results={n}&ajax=1","article.manga-card","a.card-cover",".card-title a","img@src",""],
];
const INFO: [&str; 6] = [".md-title",".md-cover-wrap img.md-cover@src",".md-author span","#synopsis",".md-status",".md-genres a.md-genre-pill"];
const INDEX: [&str; 4] = [".ch-list .ch-item","a.ch-link",".ch-num",".ch-date"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#chapter-images .page-wrapper img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[

];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
