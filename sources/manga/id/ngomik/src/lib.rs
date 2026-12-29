// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/id/ngomik and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.id.ngomik";
const NAME: &str = "Ngomik (unoriginal)";
const LANG: &str = "id";
const SITE: &str = "https://02.ngomik.cc";
const BASE: &str = "https://02.ngomik.cc";
const SLUG: &str = "ngomik";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ngomik (unoriginal) · id · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "/manga";
const PROJECT: &str = "/pj";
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

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
