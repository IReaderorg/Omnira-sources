// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/tr/arcurafansub and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.tr.arcurafansub";
const NAME: &str = "Arcura Fansub";
const LANG: &str = "tr";
const SITE: &str = "https://arcurafansub.com";
const BASE: &str = "https://arcurafansub.com";
const SLUG: &str = "arcurafansub";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Arcura Fansub · tr · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "/seri";
const PROJECT: &str = "";
const CARDS: &str = ".utao .uta .imgu, .listupd .bs .bsx, .listo .bs .bsx";
const DETAILS: &str = "div.bigcontent, div.animefull, div.main-info, div.postbody";
const TITLE: &str = ".entry-title, .ts-breadcrumb li:last-child span";
const GENRES: &str = "div.gnr a, .mgen a, .seriestugenre a";
const SUMMARY: &str = ".desc, .entry-content[itemprop=description]";
const POSTER: &str = ".infomanga > div[itemprop=image] img, .thumb img";
const CHAPTERS: &str =
    "div.bxcl li, div.cl li, #chapterlist li, ul li:has(div.chbox):has(div.eph-num)";
const PAGES: &str = "div#readerarea img";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_regional/turkish_themesia.rs"]
mod family;
#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod themesia;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
