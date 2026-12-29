// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/vi/nettruyenviet and lib-multisrc/wpcomics.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.vi.nettruyenviet";
const NAME: &str = "NetTruyenViet (unoriginal)";
const LANG: &str = "vi";
const SITE: &str = "https://nettruyenviet10.com";
const BASE: &str = "https://nettruyenviet10.com";
const SLUG: &str = "nettruyenviet";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NetTruyenViet (unoriginal) · vi · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const POPULAR: &str = "hot";
const SEARCH: &str = "tim-truyen";
const CARDS: &str = "div.items div.item";
const NEXT: &str = "a.next-page, a[rel=next]";
const PAGES: &str = "#chapter-content img, .reading-detail .page-chapter img, .chapter-content img, .page-chapter img";
const API_CHAPTERS: bool = true;
const TAGS: &[&str] = &[
    "/tag/truyenqq",
    "/tag/blogtruyen",
    "/tag/teamlanhlung",
    "/tag/tusachxinhxinh",
    "/tag/truyengihot",
    "/tag/tutientruyen",
    "/tag/ungtycomics",
    "/tag/vycomycs",
    "/tag/baotangtruyen",
    "/tag/dualeotruyen",
    "/tag/fastscan",
    "/tag/cmanga",
    "/tag/fuhu",
    "/tag/soaicacomic",
    "/tag/vlogtruyen",
    "/tag/toptruyen",
];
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
