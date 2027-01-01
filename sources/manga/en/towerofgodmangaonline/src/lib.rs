// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/towerofgodmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.towerofgodmangaonline";
const NAME: &str = "Tower Of God Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://w85.thetowerofgod.com";
const BASE: &str = "https://w85.thetowerofgod.com";
const SLUG: &str = "towerofgodmangaonline";
const ORIGINS: &[&str] = &[SITE, "https://1.bp.blogspot.com"];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Tower Of God Manga Online · en · manhwa";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[("Tower of God", "/manga/tower-of-god/")];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
