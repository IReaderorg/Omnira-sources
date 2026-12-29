// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/asmhentai and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.asmhentai";
const NAME: &str = "AsmHentai";
const LANG: &str = "multi";
const SITE: &str = "https://asmhentai.com";
const BASE: &str = "https://asmhentai.com";
const SLUG: &str = "asmhentai";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "AsmHentai · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "g";
const READER: &str = "gallery";
const DETAIL: &str = ".book_page";
const CARDS: &str = ".preview_item";
const TITLE: &str = ".caption";
const FLAG: &str = "a:has(.flag)";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = ".image a";
const COVER: &str = ".cover img";
const THUMB: &str = ".image img";
const PREVIEW: &str = ".preview_thumb";
const COUNT: &str = "t_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "q";
const SECTION: &str = ".tags";
const VALUE: &str = ".tag_list a";
const LIMITED_LATEST: bool = true;
const LANGUAGES: &[&str] = &["english", "japanese", "chinese", "all"];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
