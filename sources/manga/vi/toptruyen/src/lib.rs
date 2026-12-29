// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/vi/toptruyen and lib-multisrc/wpcomics.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.vi.toptruyen";
const NAME: &str = "Top Truyen";
const LANG: &str = "vi";
const SITE: &str = "https://www.toptruyenzone15.com";
const BASE: &str = "https://www.toptruyenzone15.com";
const SLUG: &str = "toptruyen";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Top Truyen · vi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const POPULAR: &str = "hot";
const SEARCH: &str = "tim-truyen";
const CARDS: &str = "div.item-manga div.item";
const NEXT: &str = "a.next-page, a[rel=next]";
const PAGES: &str = "div[id^=page_].page-chapter img";
const API_CHAPTERS: bool = false;
const TAGS: &[&str] = &[];
const SORT: &[(&str, &str)] = &[
    ("Updated", ""),
    ("New", "15"),
    ("Top", "10"),
    ("Month", "11"),
    ("Week", "12"),
    ("Day", "13"),
    ("Most followed", "19"),
    ("Follow", "20"),
    ("Comments", "25"),
    ("Chapters", "30"),
];

#[path = "../../../../../templates/mihon_wpcomics/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
