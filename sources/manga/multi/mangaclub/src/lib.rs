// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/mangaclub and lib-multisrc/mangaverse.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.mangaclub";
const NAME: &str = "Manga Club";
const LANG: &str = "multi";
const SITE: &str = "https://www.mangaclub.net";
const BASE: &str = "https://www.mangaclub.net";
const SLUG: &str = "mangaclub";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Club · multi · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const LANGUAGES: &[&str] = &["ar", "de", "en", "es", "fr", "id", "pt-BR", "ru"];

#[path = "../../../../../templates/mihon_mangaverse/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
