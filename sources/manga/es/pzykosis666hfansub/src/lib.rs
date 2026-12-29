// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/es/pzykosis666hfansub and lib-multisrc/foolslide.
// See NOTICE for the upstream revision and changes.
#![allow(dead_code)]

const ID: &str = "org.omnira.es.pzykosis666hfansub";
const NAME: &str = "Pzykosis666HFansub";
const LANG: &str = "es";
const SITE: &str = "https://lector.pzykosis666hfansub.com";
const BASE: &str = "https://lector.pzykosis666hfansub.com";
const SLUG: &str = "pzykosis666hfansub";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Pzykosis666HFansub · es · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const MODIFIER: &str = "";

#[path = "../../../../../templates/mihon_foolslide/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
