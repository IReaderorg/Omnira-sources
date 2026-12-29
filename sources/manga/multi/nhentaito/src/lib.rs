// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/nhentaito and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.nhentaito";
const NAME: &str = "NHentai.to";
const LANG: &str = "multi";
const SITE: &str = "https://nhentai.to";
const BASE: &str = "https://nhentai.to";
const SLUG: &str = "nhentaito";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "NHentai.to · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "g";
const READER: &str = "g";
const DETAIL: &str = "#bigcontainer";
const CARDS: &str = ".gallery a:not([rel~=sponsored])";
const TITLE: &str = ".caption";
const FLAG: &str = "";
const NEXT: &str = "a.next";
const LINK: &str = "";
const COVER: &str = "#cover img";
const THUMB: &str = "img";
const PREVIEW: &str = "#thumbnail-container .thumb-container";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "i";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "q";
const SECTION: &str = "#info-block .field-name";
const VALUE: &str = ".tags a";
const LIMITED_LATEST: bool = false;
const LANGUAGES: &[&str] = &["english", "japanese", "chinese", "korean", "all"];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
