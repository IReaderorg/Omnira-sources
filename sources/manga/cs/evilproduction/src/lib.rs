// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/cs/evilproduction and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.cs.evilproduction";
const NAME: &str = "Evil production";
const LANG: &str = "cs";
const SITE: &str = "https://evil-manga.eu";
const BASE: &str = "https://evil-manga.eu";
const SLUG: &str = "evilproduction";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Evil production · cs · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "/manga";
const PROJECT: &str = "";
const CARDS: &str = ".utao .uta .imgu, .listupd .bs .bsx, .listo .bs .bsx";
const DETAILS: &str = "div.bigcontent, div.animefull, div.main-info, div.postbody";
const TITLE: &str = ".entry-title, .ts-breadcrumb li:last-child span";
const GENRES: &str = "div.gnr a, .mgen a, .seriestugenre a";
const SUMMARY: &str = ".desc, .entry-content[itemprop=description]";
// A lazy page can itself be hidden while it loads. Exclude decorative
// avatars and spinners without dropping the real image behind them.
const POSTER: &str = ".infomanga > div[itemprop=image] img:not(.avatar[aria-hidden=true]), \
                      .thumb img:not(.avatar[aria-hidden=true])";
const CHAPTERS: &str = "div.bxcl li:not([aria-disabled=true]), div.cl li:not([aria-disabled=true]), \
                        #chapterlist li:not([aria-disabled=true]), \
                        ul li:not([aria-disabled=true]):has(div.chbox):has(div.eph-num)";
const PAGES: &str = "div#readerarea img:not(.loader[aria-hidden=true])";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
