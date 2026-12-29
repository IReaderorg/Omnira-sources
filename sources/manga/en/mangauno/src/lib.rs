// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangauno at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangauno";
const NAME: &str = "Manga.uno";
const LANG: &str = "en";
const SITE: &str = "https://manga.uno";
const BASE: &str = "https://manga.uno";
const SLUG: &str = "mangauno";
const ORIGINS: &[&str] = &[SITE, "https://xz7.fstr-cdn.com"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga.uno · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const PREFIX: &str = "m";
const API: &str = "https://manga.uno/api";

#[path = "../../../../../templates/mihon_english/json.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
