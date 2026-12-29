// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/nhentaiwebsite and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.nhentaiwebsite";
const NAME: &str = "NHentai.website";
const LANG: &str = "multi";
const SITE: &str = "https://nhentai.website";
const BASE: &str = "https://nhentai.website";
const SLUG: &str = "nhentaiwebsite";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NHentai.website · multi · manga";
const MATURE: bool = true;
const LATEST: bool = false;
const PREFIX: &str = "g";
const READER: &str = "g";
const DETAIL: &str = "#bigcontainer";
const CARDS: &str = "div.gallery";
const TITLE: &str = ".caption";
const FLAG: &str = "";
const NEXT: &str = "a.next, .pagination .current + a.page";
const LINK: &str = "a.cover";
const COVER: &str = "#cover img";
const THUMB: &str = "img";
const PREVIEW: &str = ".gallery_thumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "q";
const SECTION: &str = "#info .field-name";
const VALUE: &str = ".tags a";
const LIMITED_LATEST: bool = false;
const LANGUAGES: &[&str] = &["english", "japanese", "chinese"];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
