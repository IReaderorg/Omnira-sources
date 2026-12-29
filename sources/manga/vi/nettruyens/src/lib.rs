// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/vi/nettruyens and lib-multisrc/wpcomics.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.vi.nettruyens";
const NAME: &str = "NetTruyenS (unoriginal)";
const LANG: &str = "vi";
const SITE: &str = "https://nettruyen17s.com";
const BASE: &str = "https://nettruyen17s.com";
const SLUG: &str = "nettruyens";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NetTruyenS (unoriginal) · vi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const POPULAR: &str = "hot";
const SEARCH: &str = "tim-truyen";
const CARDS: &str = "div.items div.item";
const NEXT: &str = "ul.pagination li.active + li a";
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
