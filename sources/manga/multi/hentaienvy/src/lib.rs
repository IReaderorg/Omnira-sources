// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/hentaienvy and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.hentaienvy";
const NAME: &str = "HentaiEnvy";
const LANG: &str = "multi";
const SITE: &str = "https://hentaienvy.com";
const BASE: &str = "https://hentaienvy.com";
const SLUG: &str = "hentaienvy";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiEnvy · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "gallery";
const READER: &str = "g";
const DETAIL: &str = ".hnv-gallery-details";
const CARDS: &str = ".hnv-gallery-card";
const TITLE: &str = ".hnv-gallery-card__title";
const FLAG: &str = ".hnv-gallery-card__flag";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = "a.hnv-gallery-card__cover";
const COVER: &str = ".hnv-gallery-cover img";
const THUMB: &str = "a.hnv-gallery-card__cover img";
const PREVIEW: &str = ".gallery_thumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "load_server";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "load_dir";
const LOAD_ID: &str = "load_id";
const SEARCH_KEY: &str = "key";
const SECTION: &str = "div.hnv-gallery-entity-group";
const VALUE: &str = "a.hnv-gallery-tag";
const LIMITED_LATEST: bool = true;
const LANGUAGES: &[&str] = &[
    "english", "japanese", "spanish", "french", "korean", "german", "russian", "all",
];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");

#[cfg(test)]
mod deferred_cases;
