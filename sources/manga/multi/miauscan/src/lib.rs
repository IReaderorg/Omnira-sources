// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/miauscan and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.miauscan";
const NAME: &str = "Miau Scan";
const LANG: &str = "multi";
const SITE: &str = "https://leer.lectovela.com";
const BASE: &str = "https://leer.lectovela.com";
const SLUG: &str = "miauscan";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Miau Scan · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "/manga";
const PROJECT: &str = "";
const CARDS: &str = ".utao .uta .imgu, .listupd .bs .bsx, .listo .bs .bsx";
const DETAILS: &str = "div.bigcontent, div.animefull, div.main-info, div.postbody";
const TITLE: &str = ".entry-title, .ts-breadcrumb li:last-child span";
const GENRES: &str = ".mgen a";
const SUMMARY: &str = ".lm4-summary-full";
const POSTER: &str = "img.lm4-poster-image";
const CHAPTERS: &str =
    "div.bxcl li, div.cl li, #chapterlist li, ul li:has(div.chbox):has(div.eph-num)";
const PAGES: &str = "div#readerarea img";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
