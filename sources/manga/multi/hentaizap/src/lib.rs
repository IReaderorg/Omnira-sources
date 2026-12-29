// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/hentaizap and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.hentaizap";
const NAME: &str = "HentaiZap";
const LANG: &str = "multi";
const SITE: &str = "https://hentaizap.com";
const BASE: &str = "https://hentaizap.com";
const SLUG: &str = "hentaizap";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiZap · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "gallery";
const READER: &str = "g";
const DETAIL: &str = ".hz-gallery-details";
const CARDS: &str = ".hz-gallery-card";
const TITLE: &str = ".hz-gallery-card__title a";
const FLAG: &str = ".hz-gallery-card__flag";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = ".hz-gallery-card__cover";
const COVER: &str = ".hz-gallery-cover img";
const THUMB: &str = ".hz-gallery-card__media.thumb img";
const PREVIEW: &str = ".gallery_thumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "key";
const SECTION: &str = "div.hz-gallery-entity-group";
const VALUE: &str = "a.hz-gallery-tag";
const LIMITED_LATEST: bool = false;
const LANGUAGES: &[&str] = &[
    "english", "japanese", "spanish", "french", "korean", "german", "russian", "all",
];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
