// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/ja/raw18 and lib-multisrc/wpcomics.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.ja.raw18";
const NAME: &str = "Raw18";
const LANG: &str = "ja";
const SITE: &str = "https://raw18.moe";
const BASE: &str = "https://raw18.moe";
const SLUG: &str = "raw18";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Raw18 · ja · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const POPULAR: &str = "hot";
const SEARCH: &str = "search/manga";
const CARDS: &str = "div.items .item";
const NEXT: &str = "ul.pagination li.active + li a.page-link";
const PAGES: &str = "div.page-chapter > img, li.blocks-gallery-item img";
const API_CHAPTERS: bool = false;
const TAGS: &[&str] = &[];
const SORT: &[(&str, &str)] = &[
    ("更新日時", ""),
    ("新作", "15"),
    ("閲覧数", "10"),
    ("お気に入り", "20"),
    ("章の数", "30"),
];

#[path = "../../../../../templates/mihon_wpcomics/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
