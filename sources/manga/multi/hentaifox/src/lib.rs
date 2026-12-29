// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/hentaifox and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.hentaifox";
const NAME: &str = "HentaiFox";
const LANG: &str = "multi";
const SITE: &str = "https://hentaifox.com";
const BASE: &str = "https://hentaifox.com";
const SLUG: &str = "hentaifox";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiFox · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "gallery";
const READER: &str = "g";
const DETAIL: &str = ".gallery_top";
const CARDS: &str = "div.thumb";
const TITLE: &str = ".caption";
const FLAG: &str = "";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = ".inner_thumb a";
const COVER: &str = ".cover img";
const THUMB: &str = ".inner_thumb img";
const PREVIEW: &str = ".gallery_thumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "q";
const SECTION: &str = "ul";
const VALUE: &str = "a";
const LIMITED_LATEST: bool = true;
const LANGUAGES: &[&str] = &["english", "japanese", "chinese", "korean", "all"];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
