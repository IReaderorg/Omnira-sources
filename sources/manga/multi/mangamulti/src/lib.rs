// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/mangamulti and lib-multisrc/mangaverse.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.mangamulti";
const NAME: &str = "Manga Multi";
const LANG: &str = "multi";
const SITE: &str = "https://www.mangamulti.com";
const BASE: &str = "https://www.mangamulti.com";
const SLUG: &str = "mangamulti";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Multi · multi · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const LANGUAGES: &[&str] = &["tr", "en", "fr", "es", "ru", "ar", "pt-BR"];

#[path = "../../../../../templates/mihon_mangaverse/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
