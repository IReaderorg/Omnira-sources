// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/comicasura and lib-multisrc/mangathemesia.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.comicasura";
const NAME: &str = "Comic Asura";
const LANG: &str = "en";
const SITE: &str = "https://comicasura.net";
const BASE: &str = "https://comicasura.net";
const SLUG: &str = "comicasura";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comic Asura · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "/manga";
const PROJECT: &str = "";
const CARDS: &str = ".grid > a[href*=manga], .flex-wrap.flex a[href*=manga]";
const DETAILS: &str = "[class~=\"bg-[#222222]\"]";
const TITLE: &str = ".comic-title-content";
const GENRES: &str = "div.hidden div + div > a";
const SUMMARY: &str = ".comic-content.mobile";
const POSTER: &str = "img[alt=poster]";
const CHAPTERS: &str = ".chapter-items";
const PAGES: &str = "div > img.object-cover.mx-auto";
const DYNAMIC: bool = false;

#[path = "../../../../../templates/mihon_mangathemesia/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
