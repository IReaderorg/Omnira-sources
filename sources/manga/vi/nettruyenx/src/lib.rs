// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/vi/nettruyenx and lib-multisrc/wpcomics.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.vi.nettruyenx";
const NAME: &str = "NetTruyenX (unoriginal)";
const LANG: &str = "vi";
const SITE: &str = "https://nettruyenx.net";
const BASE: &str = "https://nettruyenx.net";
const SLUG: &str = "nettruyenx";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NetTruyenX (unoriginal) · vi · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const POPULAR: &str = "truyen-tranh-hot";
const SEARCH: &str = "tim-truyen";
const CARDS: &str = "div.items div.item";
const NEXT: &str = "a.next-page, a[rel=next]";
const PAGES: &str = "div.page-chapter > img, li.blocks-gallery-item img";
const API_CHAPTERS: bool = true;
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
