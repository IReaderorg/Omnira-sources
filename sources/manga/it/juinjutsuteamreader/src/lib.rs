// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/it/juinjutsuteamreader and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.it.juinjutsuteamreader";
const NAME: &str = "Juin Jutsu Team Reader";
const LANG: &str = "it";
const SITE: &str = "https://www.juinjutsureader.ovh";
const BASE: &str = "https://www.juinjutsureader.ovh";
const SLUG: &str = "juinjutsuteamreader";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Juin Jutsu Team Reader · it · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const MODIFIER: &str = "";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
