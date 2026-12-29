// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/id/mangacan and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.id.mangacan";
const NAME: &str = "Manga Can";
const LANG: &str = "id";
const SITE: &str = "https://mangacanblog.com";
const BASE: &str = "https://mangacanblog.com";
const SLUG: &str = "mangacan";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Can · id · manga";
const MATURE: bool = true;
const LATEST: bool = false;
const DIRECTORY: &str = "";
const PROJECT: &str = "";
const CARDS: &str = ".utao .uta .imgu, .listupd .bs .bsx, .listo .bs .bsx";
const DETAILS: &str = "div.bigcontent, div.animefull, div.main-info, div.postbody";
const TITLE: &str = ".entry-title, .ts-breadcrumb li:last-child span";
const GENRES: &str = ".seriestugenre a[href*=genre]";
const SUMMARY: &str = ".desc, .entry-content[itemprop=description]";
const POSTER: &str = ".infomanga > div[itemprop=image] img, .thumb img";
const CHAPTERS: &str =
    "div.bxcl li, div.cl li, #chapterlist li, ul li:has(div.chbox):has(div.eph-num)";
const PAGES: &str = "div.images img, img.ts-main-image";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
