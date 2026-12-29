// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/imhentai and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.imhentai";
const NAME: &str = "IMHentai";
const LANG: &str = "multi";
const SITE: &str = "https://imhentai.xxx";
const BASE: &str = "https://imhentai.xxx";
const SLUG: &str = "imhentai";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "IMHentai · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "gallery";
const READER: &str = "view";
const DETAIL: &str = ".gallery_first";
const CARDS: &str = "div.thumb";
const TITLE: &str = ".caption";
const FLAG: &str = "a:has(.thumb_flag)";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = ".inner_thumb a";
const COVER: &str = ".left_cover img";
const THUMB: &str = ".inner_thumb img";
const PREVIEW: &str = ".gthumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "q";
const SECTION: &str = "li:has(.tags_text)";
const VALUE: &str = "a.tag";
const LIMITED_LATEST: bool = false;
const LANGUAGES: &[&str] = &[
    "english", "japanese", "spanish", "french", "korean", "german", "russian", "all",
];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
