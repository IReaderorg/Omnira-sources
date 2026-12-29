// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/hentairox and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.hentairox";
const NAME: &str = "HentaiRox";
const LANG: &str = "multi";
const SITE: &str = "https://hentairox.com";
const BASE: &str = "https://hentairox.com";
const SLUG: &str = "hentairox";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiRox · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "gallery";
const READER: &str = "g";
const DETAIL: &str = ".hr-gallery-overview";
const CARDS: &str = "article.hr-gallery-card";
const TITLE: &str = ".hr-gallery-card__title";
const FLAG: &str = ".hr-gallery-card__flag";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = ".hr-gallery-card__cover";
const COVER: &str = ".hr-gallery-cover img";
const THUMB: &str = ".hr-gallery-card__media img";
const PREVIEW: &str = ".gallery_thumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "key";
const SECTION: &str = ".hr-gallery-entity-group";
const VALUE: &str = ".hr-gallery-tag";
const LIMITED_LATEST: bool = false;
const LANGUAGES: &[&str] = &["english", "japanese", "all"];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
