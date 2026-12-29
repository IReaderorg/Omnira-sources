// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/xoxocomics and lib-multisrc/wpcomics.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.xoxocomics";
const NAME: &str = "XOXO Comics";
const LANG: &str = "en";
const SITE: &str = "https://xoxocomic.com";
const BASE: &str = "https://xoxocomic.com";
const SLUG: &str = "xoxocomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "XOXO Comics · en · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const POPULAR: &str = "hot-comic";
const SEARCH: &str = "search-comic";
const CARDS: &str = "div.items div.item";
const NEXT: &str = "a.next-page, a[rel=next]";
const PAGES: &str = "div.page-chapter > img, li.blocks-gallery-item img";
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
