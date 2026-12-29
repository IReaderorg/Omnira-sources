// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/comizy and lib-multisrc/mangak.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.comizy";
const NAME: &str = "Comizy";
const LANG: &str = "en";
const SITE: &str = "https://comizy.io";
const BASE: &str = "https://comizy.io";
const SLUG: &str = "comizy";
const ORIGINS: &[&str] = &[SITE, API];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Comizy · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API: &str = "https://api.comizy.io";

#[path = "../../../../../templates/mihon_mangak/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
