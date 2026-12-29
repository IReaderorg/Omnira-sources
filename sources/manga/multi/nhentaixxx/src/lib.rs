// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/nhentaixxx and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.nhentaixxx";
const NAME: &str = "NHentai.xxx";
const LANG: &str = "multi";
const SITE: &str = "https://nhentai.xxx";
const BASE: &str = "https://nhentai.xxx";
const SLUG: &str = "nhentaixxx";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NHentai.xxx · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "g";
const READER: &str = "g";
const DETAIL: &str = ".gallery_top";
const CARDS: &str = ".galleries_box .gallery_item, .fav_item";
const TITLE: &str = ".caption";
const FLAG: &str = "";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = ".gallery_item a, .fav_item a";
const COVER: &str = ".cover img";
const THUMB: &str = ".gallery_item img, .fav_item img";
const PREVIEW: &str = ".gallery_thumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "i";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "key";
const SECTION: &str = ".tags";
const VALUE: &str = "a.tag_btn";
const LIMITED_LATEST: bool = false;
const LANGUAGES: &[&str] = &["english", "japanese", "chinese", "all"];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
