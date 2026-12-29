// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/vi/luottruyen and lib-multisrc/wpcomics.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.vi.luottruyen";
const NAME: &str = "LuotTruyen";
const LANG: &str = "vi";
const SITE: &str = "https://luottruyen999.com";
const BASE: &str = "https://luottruyen999.com";
const SLUG: &str = "luottruyen";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "LuotTruyen · vi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const POPULAR: &str = "hot";
const SEARCH: &str = "tim-truyen-nang-cao";
const CARDS: &str = "div.items div.item";
const NEXT: &str = "li.next:not(.disabled) a";
const PAGES: &str = "#view-chapter img";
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
